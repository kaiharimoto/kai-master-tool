package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.Usage
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/**
 * One crew's supervisor (Phase O, `docs/phases/O.md` §4.2), the part that is code and not a model: it starts tasks within
 * [bounds], runs at most so many at once on one connection (a lane), keeps the log — every change an appended
 * [CrewEntry], the state a fold of them — and joins, cancels and watches tasks. What a task *does* (a model's loop over
 * its tools) is handed in by the caller of [spawn], so this runs the same under a test's scripted work and the app's.
 *
 * Nothing a task says changes its bounds: a spawn is refused or granted here, by these rules, whatever the asking agent
 * wrote.
 */
class CrewEngine(
    val id: String,
    private val scope: CoroutineScope,
    private val bounds: CrewBounds = CrewBounds(),
    private val now: () -> Long,
    /** Each entry as it is appended, in order: the app writes it to the crew's file. */
    private val persist: (CrewEntry) -> Unit = {},
    /** A lane's own limit at once; the engine asks once per lane. */
    private val atOnce: (lane: String) -> Int = { bounds.atOnceApi },
) {
    private val mutex = Mutex()
    private val log = MutableStateFlow<List<CrewEntry>>(emptyList())
    private val jobs = HashMap<String, Job>()
    private val lanes = HashMap<String, Semaphore>()
    private val readTo = HashMap<String, Int>()
    private val lastProgress = HashMap<String, Long>()
    private val lastActive = HashMap<String, Long>()
    private val calls = HashMap<String, MutableList<String>>()
    private val why = HashMap<String, String>()
    private val busy = HashMap<String, Int>()
    private val ended = HashSet<String>()

    /** The log so far, in order; every view is a fold or a filter of it. */
    val entries: StateFlow<List<CrewEntry>> = log.asStateFlow()

    fun snapshot(): CrewSnapshot = CrewFold.fold(log.value)

    /** What a task's work is told and may tell its crew. */
    inner class Work internal constructor(
        val task: String,
        val role: AgentRole,
        val brief: String,
        val steps: Int,
        val parent: String,
    ) {
        /** A line of what it is doing; at most one every [CrewBounds.progressMs], so the log stays small. */
        suspend fun progress(text: String) {
            active(task)
            val t = now()
            val last = mutex.withLock { lastProgress[task] }
            if (last != null && t - last < bounds.progressMs) return
            mutex.withLock { lastProgress[task] = t }
            append(CrewEntry(0, t, task, kind = CrewEntry.PROGRESS, text = text.take(200)))
        }

        /** One model call's use. */
        suspend fun spent(u: Usage) {
            active(task)
            append(CrewEntry(0, now(), task, kind = CrewEntry.SPENT, input = u.input, output = u.output, cacheRead = u.cacheRead, cacheWrite = u.cacheWrite, costUsd = u.costUsd))
        }

        /**
         * A tool it called, by name and input: true when it has called the very same thing three times running — going round
         * in circles (`O.md` §4.4), which the caller ends.
         */
        suspend fun called(signature: String): Boolean {
            active(task)
            return mutex.withLock {
                val list = calls.getOrPut(task) { mutableListOf() }
                list += signature
                if (list.size > 3) list.removeAt(0)
                CrewRules.circling(list)
            }
        }

        /**
         * [block] run as one tool call: the watchdog never takes a task for stalled while a tool of it is working (O.1's
         * review: a long video or search went quiet for ten minutes and was ended mid-call). The tool's own limits bound it.
         */
        suspend fun <T> tool(block: suspend () -> T): T {
            mutex.withLock { busy[task] = (busy[task] ?: 0) + 1 }
            active(task)
            try {
                return block()
            } finally {
                withContext(NonCancellable) {
                    mutex.withLock { busy[task] = (busy[task] ?: 1) - 1 }
                    active(task)
                }
            }
        }

        /** Its messages not yet read. */
        fun unread(): Int = this@CrewEngine.unread(task)

        /** Its messages not yet read, marked read. */
        suspend fun inbox(): List<CrewEntry> = this@CrewEngine.inbox(task)
    }

    /** What a task's work ends with: its report, or why it failed. */
    data class Outcome(val report: String, val failed: String? = null)

    /** A spawn granted ([task]) or refused ([refused]). */
    data class Spawned(val task: String? = null, val refused: String? = null)

    /**
     * Starts a [role] for [parent] ([CrewEntry.ROOT] or one of this crew's tasks, whose role is [parentRole]) on [lane]
     * (a connection), with [brief]; [work] is what it does. It waits its turn in its lane, then runs; its report and its end
     * go to [parent]'s inbox.
     */
    suspend fun spawn(
        parent: String,
        parentRole: AgentRole?,
        role: AgentRole?,
        brief: String,
        steps: Int?,
        lane: String,
        work: suspend (Work) -> Outcome,
    ): Spawned {
        val grant = mutex.withLock {
            val crew = CrewFold.fold(log.value)
            CrewRules.refusal(crew, parent, parentRole, role, bounds)?.let { return Spawned(refused = it) }
            if (brief.isBlank()) return Spawned(refused = "A brief is needed: what to find, and how to report it.")
            Triple("t${crew.tasks.size + 1}", role!!, CrewRules.steps(role, steps))
        }
        val (task, r, s) = grant
        append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.SPAWNED, text = brief.trim(), role = r.name, parent = parent, steps = s))
        val job = scope.launch {
            var outcome: Outcome? = null
            var cancelled = false
            try {
                laneOf(lane).withPermit {
                    append(CrewEntry(0, now(), task, kind = CrewEntry.STARTED))
                    active(task)
                    val watch = launch { watchdog(task) }
                    try {
                        outcome = work(Work(task, r, brief.trim(), s, parent))
                    } finally {
                        watch.cancel()
                    }
                }
            } catch (c: CancellationException) {
                cancelled = true
                throw c
            } catch (t: Throwable) {
                outcome = Outcome("", t.message ?: t::class.simpleName ?: "failed")
            } finally {
                withContext(NonCancellable) {
                    val o = outcome
                    val stalled = mutex.withLock { why.remove(task) }
                    when {
                        o != null && o.failed == null -> {
                            if (o.report.isNotBlank()) append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.REPORT, text = o.report))
                            append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.ENDED, state = CrewEntry.DONE))
                        }
                        o != null -> {
                            if (o.report.isNotBlank()) append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.REPORT, text = o.report))
                            append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.ENDED, state = CrewEntry.FAILED, text = o.failed!!))
                        }
                        stalled != null -> append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.ENDED, state = CrewEntry.FAILED, text = stalled))
                        else -> append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.ENDED, state = CrewEntry.CANCELLED, text = if (cancelled) "Cancelled." else "Ended."))
                    }
                    mutex.withLock {
                        jobs.remove(task)
                        ended += task
                    }
                }
            }
        }
        // A task cancelled before it ever began never reaches its finally: its end is said here, so it is never "waiting
        // its turn" for ever (and never counted among those at work).
        job.invokeOnCompletion {
            scope.launch(NonCancellable) {
                val unsaid = mutex.withLock { ended.add(task) }
                if (unsaid) append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.ENDED, state = CrewEntry.CANCELLED, text = "Cancelled before it began."))
            }
        }
        mutex.withLock { if (!job.isCompleted) jobs[task] = job }
        return Spawned(task = task)
    }

    /**
     * Waits until [ids] have ended — [all] of them, or any one — or [timeoutMs] passes; their views as they stand then.
     * Ids not of this crew are left out.
     */
    suspend fun wait(ids: List<String>, all: Boolean, timeoutMs: Long): List<TaskView> {
        val known = ids.filter { snapshot().task(it) != null }
        if (known.isEmpty()) return emptyList()
        withTimeoutOrNull(timeoutMs) {
            log.first { entries ->
                val s = CrewFold.fold(entries)
                val ended = known.map { s.task(it)?.state?.ended == true }
                if (all) ended.all { it } else ended.any { it }
            }
        }
        val s = snapshot()
        return known.mapNotNull { s.task(it) }
    }

    /** A note from [from] to [to] (a task of this crew or the root); why not, or null when sent. */
    suspend fun send(from: String, to: String, text: String): String? {
        if (text.isBlank()) return "An empty note is not sent."
        if (to != CrewEntry.ROOT && snapshot().task(to) == null) return "There is no task $to in this crew."
        if (to == from) return "A note to yourself is not sent."
        append(CrewEntry(0, now(), from, to = to, kind = CrewEntry.NOTE, text = text.trim()))
        return null
    }

    fun unread(task: String): Int {
        val after = readTo[task] ?: 0
        return CrewView.inbox(log.value, task, after).size
    }

    suspend fun inbox(task: String): List<CrewEntry> = mutex.withLock {
        val after = readTo[task] ?: 0
        val got = CrewView.inbox(log.value, task, after)
        readTo[task] = log.value.lastOrNull()?.seq ?: after
        got
    }

    /** Cancels [ids] and every task they started, deepest first; how many were still running. */
    suspend fun cancel(ids: Collection<String>): Int {
        val s = snapshot()
        val all = LinkedHashSet<String>()
        fun add(id: String) {
            s.children(id).forEach { add(it.id) }
            all += id
        }
        ids.forEach(::add)
        val toCancel = mutex.withLock { all.mapNotNull { jobs[it] } }
        toCancel.forEach { it.cancel() }
        return toCancel.size
    }

    /** Cancels every running task of the crew. */
    suspend fun cancelAll(): Int = cancel(snapshot().active.map { it.id })

    private suspend fun append(e: CrewEntry) {
        mutex.withLock {
            val entry = e.copy(seq = (log.value.lastOrNull()?.seq ?: 0) + 1)
            log.value = log.value + entry
            persist(entry)
        }
    }

    private suspend fun laneOf(lane: String): Semaphore = mutex.withLock {
        lanes.getOrPut(lane) { Semaphore(atOnce(lane).coerceAtLeast(1)) }
    }

    private suspend fun active(task: String) = mutex.withLock { lastActive[task] = now() }

    /** Ends a task that has written nothing to the log for [CrewBounds.stallMs]. */
    private suspend fun watchdog(task: String) {
        while (true) {
            delay(bounds.stallMs / 4)
            val (last, working) = mutex.withLock { lastActive[task] to ((busy[task] ?: 0) > 0) }
            val quiet = now() - (last ?: now())
            if (!working && quiet >= bounds.stallMs) {
                mutex.withLock {
                    why[task] = "Stalled: nothing for ${bounds.stallMs / 60_000} minutes."
                    jobs[task]
                }?.cancel()
                return
            }
        }
    }
}
