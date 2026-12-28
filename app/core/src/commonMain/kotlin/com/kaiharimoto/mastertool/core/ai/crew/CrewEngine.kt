package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.async.Awake
import com.kaiharimoto.mastertool.core.ai.Usage
import kotlin.concurrent.Volatile
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext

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
    /** O.2: what the crew may spend, held here in code; null is none (the panel's own scouts, as in O.1). */
    private val budget: CrewBudget? = null,
    /** O.2: the plan's week used now, in percent, for a plan budget; null when it cannot be read. */
    private val planNow: suspend () -> Double? = { null },
    /**
     * O.2: the one question at [CrewBudget.ASK_AT]: true to go on to the end of the budget. Every tool waits while it is
     * asked — the run is parked between calls, never in the middle of one.
     */
    private val ask: suspend (String) -> Boolean = { false },
    /** O.2: the profile it runs under, written as the log's first entry. */
    private val profile: RunProfile? = null,
    /**
     * O.2b: the log of this crew as an earlier run of the app left it, taken up again. Its tasks begun and never ended are
     * marked stopped — the app closed under them — and can be resumed; its budget's question, stop and end hold as they were.
     */
    history: List<CrewEntry> = emptyList(),
    /** O.4a: who holds what, across every crew and the app's own learning jobs; null where nothing is claimed. */
    private val board: ClaimBoard? = null,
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
    private val endSaid = HashSet<String>()

    /** Those a Stop has found and not yet reached: they start nothing meanwhile. */
    private val calledOff = HashSet<String>()

    // O.2, the budget: asked once, stopped once; rounds and time since the stop, per task, for the grace.
    private var asked = false
    @Volatile private var stopped: String? = null
    private var stoppedAt = 0L
    private val roundsAfter = HashMap<String, Int>()
    private val drafts = HashMap<String, String>()
    private val cut = HashMap<String, String>()
    private val parked = MutableStateFlow(false)
    private val checking = Mutex()
    // A crew run ends when the root's answer is done and no task works (O.2a's review, 3): the budget is read no more.
    @Volatile private var over = false
    @Volatile private var rootIdle = false
    @Volatile private var rootSeen = false
    // Read from its log, and its root has done nothing since; and cut off in its answer, so that it is owed a turn (B457).
    @Volatile private var left = false
    @Volatile private var rootOwed = false
    private var ticker: Job? = null

    /** The clock as the ticker or an entry last had it, null while none beats: what is past it by far, the computer slept through. */
    private var looked: Long? = null

    init {
        if (history.isNotEmpty()) {
            log.value = history.sortedBy { it.seq }
            // Folded as if live: what was working had no end written, and the app closed under it.
            val was = CrewFold.fold(log.value, live = true)
            // A question answered stays answered; one the app closed under is asked again if it still stands.
            asked = log.value.any { it.kind == CrewEntry.BUDGET && it.state == CrewEntry.GOING_ON }
            stopped = was.limit
            over = was.over
            rootSeen = log.value.any { it.kind == CrewEntry.ROOT_BUSY }
            rootIdle = true
            left = true
            val seq0 = log.value.last().seq
            val marks = was.tasks.filter { it.state == TaskState.RUNNING }
                .mapIndexed { k, t -> CrewEntry(seq0 + k + 1, now(), t.id, to = t.parent, kind = CrewEntry.ENDED, state = CrewEntry.STOPPED, text = "The app closed while it worked.") }
            // Tasks waiting their turn were never begun: cancelled, never resumed.
            val queued = was.tasks.filter { it.state == TaskState.QUEUED }
                .mapIndexed { k, t -> CrewEntry(seq0 + marks.size + k + 1, now(), t.id, to = t.parent, kind = CrewEntry.ENDED, state = CrewEntry.CANCELLED, text = CrewClock.CLOSED_BEFORE) }
            // What else the app left open is closed where it was last alive (CrewClock): the root's turn, the budget's question.
            var seq = seq0 + marks.size + queued.size
            val rootOpen = log.value.lastOrNull { it.kind == CrewEntry.ROOT_BUSY || it.kind == CrewEntry.ROOT_IDLE }?.kind == CrewEntry.ROOT_BUSY
            val askOpen = log.value.lastOrNull { it.kind == CrewEntry.BUDGET }?.state == CrewEntry.ASKED
            val closes = listOfNotNull(
                if (rootOpen) CrewEntry(++seq, now(), CrewEntry.ROOT, kind = CrewEntry.ROOT_IDLE, text = CrewClock.CLOSED) else null,
                if (askOpen) CrewEntry(++seq, now(), CrewEntry.SUPERVISOR, kind = CrewEntry.BUDGET, state = CrewEntry.CLOSED, text = CrewClock.CLOSED) else null,
            )
            (marks + queued).forEach { endSaid += it.from }
            log.value = log.value + marks + queued + closes
            (marks + queued + closes).forEach(persist)
        } else if (profile != null) {
            // Its first entry, written before anything can be spawned: nothing else touches the log yet.
            val first = CrewEntry(1, now(), CrewEntry.SUPERVISOR, kind = CrewEntry.PROFILE, text = RunProfile.encode(profile))
            log.value = listOf(first)
            persist(first)
        }
        if (budget != null && budget.budget.sanitised().kind != RunBudget.NONE) ticker = scope.launch {
            var beat = 0
            mutex.withLock { looked = now() }
            while (!over) {
                delay(CrewBudget.TICK_MS)
                look()
                // Once a minute while it works, a sign of life: the clock's evidence that the app was running (CrewClock).
                if (++beat % 4 == 0 && snapshot().active.isNotEmpty()) append(CrewEntry(0, now(), CrewEntry.SUPERVISOR, kind = CrewEntry.ALIVE))
                check()
                graceDue()
                // Spent, and every task ended: nothing is left to watch.
                if (stopped != null && snapshot().active.isEmpty()) break
            }
            mutex.withLock { looked = null }
        }
    }

    /** Whether the clock leapt since it was last looked at ([CrewClock.LEAP_MS]): said in the log, and its stop's grace goes on from it. */
    private suspend fun look() = mutex.withLock { leaps() }

    /** [look], by whoever holds the [mutex]. */
    private fun leaps() {
        val before = looked?.takeUnless { over } ?: return
        val at = now()
        looked = at
        if (at - before in -CrewClock.LEAP_MS..CrewClock.LEAP_MS) return
        if (stopped != null) stoppedAt += at - before
        write(CrewEntry(0, before, CrewEntry.SUPERVISOR, kind = CrewEntry.ALIVE))
        write(CrewEntry(0, at, CrewEntry.SUPERVISOR, kind = CrewEntry.ALIVE, text = CrewClock.LEAPT))
    }

    /** The budget's words once it is spent, else null: a task told this writes its report and stops. */
    val limited: String? get() = stopped

    /** True once the crew's run is over: its budget is read no more, and its conversation goes on as an ordinary one. */
    val ended: Boolean get() = over

    /** Stops the crew's clock for good: a crew replaced by another, or the app letting it go. */
    fun close() {
        over = true
        ticker?.cancel()
    }

    /** The root is answering: its time is working time (O.2b), said once a turn. */
    suspend fun rootBusy() = mutex.withLock {
        if (over) return@withLock
        left = false
        rootOwed = false
        val was = rootIdle
        rootIdle = false
        if (was || !rootSeen) put(CrewEntry(0, now(), CrewEntry.ROOT, kind = CrewEntry.ROOT_BUSY))
        rootSeen = true
    }


    /**
     * The share of its budget used now, for the crew's line (O.2b): a minutes budget counts working time ([CrewClock]),
     * never the night; a plan's share is not shown, since it cannot be read.
     */
    fun shownUsed(): Double? = budget?.let { b ->
        val kind = b.budget.sanitised().kind
        if (kind == RunBudget.PLAN) null
        else b.measure(log.value, if (kind == RunBudget.CLOCK) b.started + CrewClock.worked(log.value, now(), live = true) else now()).used
    }

    private suspend fun measure(b: CrewBudget): CrewBudget.Measure {
        val entries = log.value
        val kind = b.budget.sanitised().kind
        // A minutes budget reads the clock as [CrewBudget.started] plus the working time folded from the log.
        val clock = if (kind == RunBudget.CLOCK) b.started + CrewClock.worked(entries, now(), live = true) else now()
        return b.measure(entries, clock, if (kind == RunBudget.PLAN) planNow() else null)
    }

    /**
     * The root's answer is done (O.2a's review, 3): when no task is working, the crew's run is over — said in the log, its
     * clock stopped. A task still working ends it when it ends; the root asking again takes it back.
     */
    /** The root's answer is in and nothing cues it again; [why] is why its run ended (G1), kept in the log. */
    suspend fun rootDone(why: String? = null) {
        mutex.withLock {
            if (!rootIdle) put(CrewEntry(0, now(), CrewEntry.ROOT, kind = CrewEntry.ROOT_IDLE, why = why))
            rootIdle = true
            left = false
            rootOwed = false
            if (why != null) endedWhy = why
        }
        endIfIdle()
    }

    /**
     * What the app closed under is taken up again, and nothing of its root was heard since. One [cutOff] in its answer is owed a
     * turn, and the run does not end with its agents' before it (B457); one that had answered is done, and the run ends with
     * them, instead of standing open until its clock runs out (B459).
     */
    suspend fun takenUp(cutOff: Boolean) {
        mutex.withLock {
            if (!left) return
            rootOwed = cutOff
            // Done, it waits for nobody's Go on.
            left = cutOff
        }
        endIfIdle()
    }

    /** Why the root's run last ended, for the run's end entry. */
    private var endedWhy: String? = null

    /** Looked at and ended under the one lock [resume] takes: an agent told to go on meanwhile is seen, or finds the run over (B1228). */
    private suspend fun endIfIdle() = mutex.withLock {
        if (over || budget == null || !rootIdle || rootOwed) return@withLock
        val crew = snapshot()
        if (crew.active.isNotEmpty()) return@withLock
        // Left by the app and silent since: an agent that still waits for the person's Go on keeps the run open.
        if (left && crew.tasks.any { it.state == TaskState.STOPPED && it.resumable }) return@withLock
        over = true
        put(CrewEntry(0, now(), CrewEntry.SUPERVISOR, kind = CrewEntry.BUDGET, text = "The swarm's run is over.", state = CrewEntry.OVER, why = endedWhy))
        ticker?.cancel()
    }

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
        /** O.2b: the part its work last began before the app closed under it, or empty for a fresh start. */
        val lastPart: String = "",
    ) {
        /** O.2b: its work begins a part, [name]: a resume starts again at the start of the last part begun. */
        suspend fun part(name: String) {
            currentCoroutineContext().ensureActive()
            active(task)
            append(CrewEntry(0, now(), task, kind = CrewEntry.PART, text = name.take(120)))
        }

        /** O.2b: its transcript passed its cap: said once, and it is no longer resumable. */
        suspend fun transcriptFull() {
            append(CrewEntry(0, now(), task, kind = CrewEntry.TRANSCRIPT_FULL))
        }

        /** A line of what it is doing; at most one every [CrewBounds.progressMs], so the log stays small. */
        suspend fun progress(text: String) {
            currentCoroutineContext().ensureActive()
            active(task)
            val t = now()
            val last = mutex.withLock { lastProgress[task] }
            if (last != null && t - last < bounds.progressMs) return
            mutex.withLock { lastProgress[task] = t }
            append(CrewEntry(0, t, task, kind = CrewEntry.PROGRESS, text = text.take(200)))
        }

        /** One model call's use. Past the budget's stop, the second call after it cuts the task, with its last words as its report. */
        suspend fun spent(u: Usage, served: String = "") {
            // A task cut off or cancelled ends at its next word to the engine, whatever its own code catches (O.2).
            currentCoroutineContext().ensureActive()
            active(task)
            // The call that reaches the stop is not one after it: only calls made once it was spent count toward the grace.
            val after = stopped != null
            append(CrewEntry(0, now(), task, kind = CrewEntry.SPENT, input = u.input, output = u.output, cacheRead = u.cacheRead, cacheWrite = u.cacheWrite, costUsd = u.costUsd, served = served.ifBlank { null }))
            check()
            // Past the grace only: the calls up to it may be the one under way at the stop and the one writing the report,
            // whose words come after its use is counted (AgentLoop's Round before its Appended). A call that asks for no
            // tool ends the loop by itself; [CrewBudget.GRACE_MS] bounds the rest.
            val past = mutex.withLock {
                if (!after) false else {
                    val n = (roundsAfter[task] ?: 0) + 1
                    roundsAfter[task] = n
                    n > CrewBudget.GRACE_ROUNDS
                }
            }
            if (past) cutOff(task)
        }

        /** What it has written so far: its report if the budget cuts it off before it ends. */
        suspend fun draft(text: String) {
            currentCoroutineContext().ensureActive()
            if (text.isNotBlank()) mutex.withLock { drafts[task] = text }
        }

        /** The budget's words once it is spent, else null. */
        val limited: String? get() = stopped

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
            // Parked while the person is asked about the budget; refused once it is spent (O.2): held here, whatever the
            // caller does with [limited].
            currentCoroutineContext().ensureActive()
            parked.first { !it }
            check()
            stopped?.let { throw IllegalStateException(it) }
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
    /** [served]: the model the provider last said answered (2026-12), kept on the task's end; empty when unsaid. */
    data class Outcome(val report: String, val failed: String? = null, val served: String = "")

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
        model: String = "",
        /** O.4a: what it may write or read; a write claim another holds is waited for, or refused when [waitClaims] is false. */
        claims: List<Claim> = emptyList(),
        waitClaims: Boolean = true,
        work: suspend (Work) -> Outcome,
    ): Spawned {
        // Its name, its line in the log and its job, all under one lock: no two have one name, and a Stop finds whatever the log has.
        val (task, job) = mutex.withLock {
            // Whoever starts it may have been stopped as it waited here.
            currentCoroutineContext().ensureActive()
            if (parent in calledOff) return Spawned(refused = "$parent was stopped. Nothing more is started.")
            stopped?.let { return Spawned(refused = "$it Nothing more is started.") }
            val crew = CrewFold.fold(log.value)
            CrewRules.refusal(crew, parent, parentRole, role, bounds)?.let { return Spawned(refused = it) }
            if (brief.isBlank()) return Spawned(refused = "A brief is needed: what to find, and how to report it.")
            claims.firstOrNull { !Claim.valid(it.resource) }?.let { return Spawned(refused = "“${it.resource}” is not a thing a task can claim.") }
            if (claims.isNotEmpty() && board == null) return Spawned(refused = "This swarm holds no claims: it can only look.")
            val task = "t${crew.tasks.size + 1}"
            val r = role!!
            val s = CrewRules.steps(role, steps)
            if (claims.isNotEmpty() && board != null) {
                // Its starter's claim is shared (one line of work); a task further up its line holding one is refused here —
                // queued, it would wait on a task that waits on it. The board's lock is inside the engine's, never round it.
                val line = ancestors(parent)
                val shares = if (parent == CrewEntry.ROOT) emptySet() else setOf(holder(parent))
                val blocked = board.blocker(holder(task), claims, shares)
                if (blocked != null && blocked.second in line.map(::holder)) {
                    return Spawned(refused = "${blocked.first} is held by a task that started this one: it would wait on itself. Claim it from that task's own work instead.")
                }
                if (blocked != null && !waitClaims) return Spawned(refused = "${blocked.first} is being written by ${blocked.second}, and this was not to wait.")
            }
            put(
                CrewEntry(
                    0, now(), task, to = parent, kind = CrewEntry.SPAWNED, text = brief.trim(), role = r.name, parent = parent, steps = s, lane = lane,
                    model = model.ifBlank { null }, claims = claims.map { it.toString() }.ifEmpty { null },
                ),
            )
            task to jobOf(task, parent, r, brief.trim(), s, lane, resumed = false, lastPart = "", claims = claims, work = work)
        }
        job.start()
        return Spawned(task = task)
    }

    /** A task's name on the claim board: this crew's and its own. */
    private fun holder(task: String) = "$id/$task"

    /** [task] and every task above it in its line, up to the root (whose claims are none). */
    private fun ancestors(task: String): List<String> {
        val crew = CrewFold.fold(log.value)
        val out = ArrayList<String>()
        var at = task
        while (at != CrewEntry.ROOT && at.isNotEmpty() && at !in out) {
            out += at
            at = crew.task(at)?.parent ?: break
        }
        return out
    }

    /**
     * Takes up again a task the app closed under (O.2b): one the log shows stopped, resumable, of a [role] this build
     * knows. It runs again under its own id, in its own lane, with [CrewEngine.Work.lastPart] saying where its work
     * stands; the work picks its transcript up from there. Why not, or null when it is running again.
     */
    suspend fun resume(task: String, role: AgentRole?, work: suspend (Work) -> Outcome): String? {
        val job = mutex.withLock {
            if (over) return "This swarm's run is over: start a new one."
            stopped?.let { return "$it Nothing more is started." }
            val v = CrewFold.fold(log.value).task(task) ?: return "There is no task $task in this swarm."
            if (v.state != TaskState.STOPPED) return "$task is not stopped: it is ${v.state.word}."
            if (!v.resumable) return "$task's transcript passed its cap: it cannot be taken up again, only started anew."
            if (role == null || role.name != v.role) return "$task's role, ${v.role}, is not one this version knows."
            endSaid.remove(task)
            roundsAfter.remove(task)
            calls.remove(task)
            // Said before it is launched, so nothing reads it as still stopped meanwhile; and before the lock is let go, so that the
            // run cannot end in between, nor two hands both have it go on (B1228).
            put(CrewEntry(0, now(), task, kind = CrewEntry.RESUMED))
            jobOf(task, v.parent, role, v.brief, v.steps, v.lane, resumed = true, lastPart = v.part, claims = v.claims.mapNotNull(Claim::parse), work = work)
        }
        job.start()
        return null
    }

    /** The job of [task], among those a Stop finds, and not begun: its caller holds the lock, and starts it once it has let go. */
    private fun jobOf(
        task: String,
        parent: String,
        r: AgentRole,
        brief: String,
        s: Int,
        lane: String,
        resumed: Boolean,
        lastPart: String,
        claims: List<Claim> = emptyList(),
        work: suspend (Work) -> Outcome,
    ): Job {
        val job = scope.launch(start = CoroutineStart.LAZY) {
            var outcome: Outcome? = null
            var cancelled = false
            var claimed = false
            try {
                // O.4a: its claims before its lane — a task waiting for a writer to finish holds no lane meanwhile.
                if (claims.isNotEmpty() && board != null) {
                    val shares = if (parent == CrewEntry.ROOT) emptySet() else setOf(holder(parent))
                    board.take(holder(task), claims, wait = true, shares = shares) { why -> append(CrewEntry(0, now(), task, kind = CrewEntry.CONFLICT, text = why)) }
                    claimed = true
                    append(CrewEntry(0, now(), task, kind = CrewEntry.CLAIMED, text = claims.joinToString(", ")))
                }
                laneOf(lane).withPermit {
                    if (!resumed) append(CrewEntry(0, now(), task, kind = CrewEntry.STARTED))
                    active(task)
                    val watch = launch { watchdog(task) }
                    try {
                        outcome = work(Work(task, r, brief, s, parent, lastPart))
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
                    if (claimed && board != null) {
                        board.release(holder(task))
                        append(CrewEntry(0, now(), task, kind = CrewEntry.RELEASED, text = claims.joinToString(", ")))
                    }
                    val o = outcome
                    val stalled = mutex.withLock { why.remove(task) }
                    val (budgetCut, draft) = mutex.withLock { cut.remove(task) to drafts.remove(task) }
                    when {
                        budgetCut != null && o == null -> {
                            if (!draft.isNullOrBlank()) append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.REPORT, text = draft))
                            append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.ENDED, state = if (draft.isNullOrBlank()) CrewEntry.CANCELLED else CrewEntry.DONE, text = budgetCut))
                        }
                        o != null && o.failed == null -> {
                            if (o.report.isNotBlank()) append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.REPORT, text = o.report))
                            append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.ENDED, state = CrewEntry.DONE, served = o.served.ifBlank { null }))
                        }
                        o != null -> {
                            if (o.report.isNotBlank()) append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.REPORT, text = o.report))
                            append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.ENDED, state = CrewEntry.FAILED, text = o.failed!!, served = o.served.ifBlank { null }))
                        }
                        stalled != null -> append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.ENDED, state = CrewEntry.FAILED, text = stalled))
                        else -> append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.ENDED, state = CrewEntry.CANCELLED, text = if (cancelled) "Cancelled." else "Ended."))
                    }
                    mutex.withLock {
                        jobs.remove(task)
                        endSaid += task
                    }
                    endIfIdle()
                }
            }
        }
        // A task cancelled before it ever began never reaches its finally: its end is said here, so it is never "waiting
        // its turn" for ever (and never counted among those at work).
        job.invokeOnCompletion {
            // On the engine's own scope, finishing whatever happens to the caller: never a NonCancellable job.
            scope.launch {
                withContext(NonCancellable) {
                    val unsaid = mutex.withLock { endSaid.add(task) }
                    if (unsaid) {
                        append(CrewEntry(0, now(), task, to = parent, kind = CrewEntry.ENDED, state = CrewEntry.CANCELLED, text = "Cancelled before it began."))
                        endIfIdle()
                    }
                }
            }
        }
        jobs[task] = job
        return job
    }

    /** What [of] first makes of the crew as it stands, waited for as long as [timeoutMs]; null when it made nothing of it by then. */
    suspend fun <T : Any> until(timeoutMs: Long, of: (CrewSnapshot) -> T?): T? =
        Awake.until(timeoutMs) { log.mapNotNull { of(CrewFold.fold(it)) }.first() }

    /**
     * Waits until [ids] have ended — [all] of them, or any one — or [timeoutMs] passes; their views as they stand then.
     * Ids not of this crew are left out.
     */
    suspend fun wait(ids: List<String>, all: Boolean, timeoutMs: Long, waiter: String? = null): List<TaskView> {
        val known = ids.filter { snapshot().task(it) != null }
        if (known.isEmpty()) return emptyList()
        // The root waiting on its agents is not working on its own (O.2b): its wait is marked, and the clock follows them.
        val marks = waiter == CrewEntry.ROOT && budget != null && !over
        if (marks) append(CrewEntry(0, now(), CrewEntry.ROOT, kind = CrewEntry.ROOT_WAITING))
        try {
            Awake.until(timeoutMs) {
                log.first { entries ->
                    val s = CrewFold.fold(entries)
                    val ended = known.map { s.task(it)?.state?.ended == true }
                    if (all) ended.all { it } else ended.any { it }
                }
            }
        } finally {
            if (marks) withContext(NonCancellable) { append(CrewEntry(0, now(), CrewEntry.ROOT, kind = CrewEntry.ROOT_WOKE)) }
        }
        val s = snapshot()
        return known.mapNotNull { s.task(it) }
    }

    /** A note from [from] to [to] (a task of this crew or the root); why not, or null when sent. */
    suspend fun send(from: String, to: String, text: String): String? {
        if (text.isBlank()) return "An empty note is not sent."
        if (to != CrewEntry.ROOT && snapshot().task(to) == null) return "There is no task $to in this swarm."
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
        return cancelled { ids }
    }

    /** [cancel] of those [which] names in the crew as it stands, looked for under the lock whatever begins takes. */
    private suspend fun cancelled(which: (CrewSnapshot) -> Collection<String>): Int {
        val all = LinkedHashSet<String>()
        val found = mutex.withLock {
            val s = snapshot()
            fun add(id: String) {
                s.children(id).forEach { add(it.id) }
                all += id
            }
            which(s).forEach(::add)
            calledOff += all
            all.mapNotNull { jobs[it] }
        }
        // Out of the lock: what a task was in the middle of is let go of here.
        found.forEach { it.cancel() }
        withContext(NonCancellable) { mutex.withLock { calledOff -= all } }
        return found.size
    }

    /** Cancels every running task of the crew. */
    suspend fun cancelAll(): Int = cancelled { s -> s.active.map { it.id } }

    /** O.2b: [task] can never be taken up again — its transcript is gone or torn — said in the log, with [why]. */
    suspend fun unresumable(task: String, why: String) {
        append(CrewEntry(0, now(), task, kind = CrewEntry.TRANSCRIPT_FULL, text = why))
    }

    /**
     * O.2b: [task] waits on the person in the Questions tray for [question]: its waiting is not working time ([CrewClock]),
     * and the stall watch leaves it (it waits inside its tool call). [answered] ends the wait.
     */
    suspend fun waiting(task: String, question: String) {
        append(CrewEntry(0, now(), task, to = CrewEntry.PERSON, kind = CrewEntry.WAITING, text = question.take(500)))
    }

    /** O.2b: the person answered [task]'s question in the tray — yes or no, said in the log. */
    suspend fun answered(task: String, yes: Boolean) {
        append(CrewEntry(0, now(), CrewEntry.PERSON, to = task, kind = CrewEntry.ANSWERED, text = if (yes) "yes" else "no"))
    }

    /**
     * The panel's own conversation, the crew's root, spends from the same budget (O.2): each of its model calls is logged
     * here and the budget read after it.
     */
    suspend fun rootSpent(u: Usage) {
        rootBusy()
        append(CrewEntry(0, now(), CrewEntry.ROOT, kind = CrewEntry.SPENT, input = u.input, output = u.output, cacheRead = u.cacheRead, cacheWrite = u.cacheWrite, costUsd = u.costUsd))
        check()
    }

    /**
     * Before one of the root's tools: waits while the person is asked about the budget, reads it, and answers the budget's
     * words once it is spent (the root is told to write its answer), else null.
     */
    suspend fun beforeRootTool(): String? {
        rootBusy()
        if (over) return null
        parked.first { !it }
        check()
        return stopped
    }

    /**
     * Reads the budget (O.2): at [CrewBudget.ASK_AT] the person is asked once, the crew parked meanwhile, but not
     * where it uses its whole budget unattended ([RunProfile.asksNearEnd]); at 1, or when it cannot be read, it is spent — every task is told at its next tool, nothing more starts, and those still waiting their
     * turn are cancelled.
     */
    private suspend fun check() {
        val b = budget ?: return
        if (over || stopped != null || b.budget.sanitised().kind == RunBudget.NONE) return
        look()
        checking.withLock {
            if (over || stopped != null) return
            val m = measure(b)
            val used = m.used
            when {
                used == null || used >= 1.0 -> stop(b.spentWords(m))
                used >= CrewBudget.ASK_AT && !asked && profile?.asksNearEnd != false -> {
                    asked = true
                    val q = b.askWords(m)
                    parked.value = true
                    // The beat waits with it: how long the person takes is no leap.
                    mutex.withLock { looked = null }
                    append(CrewEntry(0, now(), CrewEntry.SUPERVISOR, to = CrewEntry.PERSON, kind = CrewEntry.BUDGET, text = q, state = CrewEntry.ASKED))
                    val goOn = try {
                        ask(q)
                    } catch (c: CancellationException) {
                        throw c
                    } catch (_: Throwable) {
                        false
                    } finally {
                        parked.value = false
                        withContext(NonCancellable) { mutex.withLock { looked = now() } }
                    }
                    // The run ended, or was let go of, while it was asked: there is nothing left to go on with or to stop (B93).
                    if (over) return
                    if (goOn) append(CrewEntry(0, now(), CrewEntry.PERSON, kind = CrewEntry.BUDGET, text = "Go on.", state = CrewEntry.GOING_ON))
                    else stop("The person stopped it at ${(used * 100).toInt()} % of its budget of ${b.budget.words}.")
                }
            }
        }
    }

    private suspend fun stop(words: String) {
        val waiting = mutex.withLock {
            stopped = words
            stoppedAt = now()
            CrewFold.fold(log.value).tasks.filter { it.state == TaskState.QUEUED }.mapNotNull { jobs[it.id] }
        }
        parked.value = false
        append(CrewEntry(0, now(), CrewEntry.SUPERVISOR, kind = CrewEntry.BUDGET, text = words, state = CrewEntry.STOPPED))
        waiting.forEach { it.cancel() }
    }

    /** After a stop, a task that has not ended within [CrewBudget.GRACE_MS] is cut, with what it wrote. */
    private suspend fun graceDue() {
        if (stopped == null || now() - stoppedAt < CrewBudget.GRACE_MS) return
        snapshot().active.forEach { cutOff(it.id) }
    }

    private suspend fun cutOff(task: String) {
        val job = mutex.withLock {
            if (task in cut) return
            cut[task] = "Stopped: ${stopped ?: "its budget is spent."}"
            jobs[task]
        }
        job?.cancel()
    }

    private suspend fun append(e: CrewEntry) = mutex.withLock { put(e) }

    /** [append], for one that holds the lock. */
    private fun put(e: CrewEntry) {
        leaps()
        write(e)
    }

    private fun write(e: CrewEntry) {
        val entry = e.copy(seq = (log.value.lastOrNull()?.seq ?: 0) + 1)
        log.value = log.value + entry
        persist(entry)
    }

    private suspend fun laneOf(lane: String): Semaphore = mutex.withLock {
        lanes.getOrPut(lane) { Semaphore(atOnce(lane).coerceAtLeast(1)) }
    }

    private suspend fun active(task: String) = mutex.withLock { lastActive[task] = now() }

    /** Ends a task that has written nothing to the log for [CrewBounds.stallMs]. */
    private suspend fun watchdog(task: String) {
        val beat = bounds.stallMs / 4
        var before = now()
        while (true) {
            delay(beat)
            // What the computer slept through, or its clock was set by, is no quiet of the task's.
            val at = now()
            val gone = at - before
            before = at
            if (gone !in 0..beat + CrewClock.LEAP_MS) mutex.withLock {
                lastActive[task]?.let { lastActive[task] = minOf(if (gone > 0) it + gone - beat else it, at) }
            }
            // A crew parked on the person's answer is waiting, not stalled: its quiet starts again when they answer.
            if (parked.value) {
                active(task)
                continue
            }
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
