package com.kaiharimoto.neue.ai.crew

import com.kaiharimoto.mastertool.core.ai.crew.CrewCarryOn
import com.kaiharimoto.mastertool.core.ai.web.OneLine
import com.kaiharimoto.mastertool.core.ai.crew.CrewEnds
import com.kaiharimoto.mastertool.core.ai.crew.Assumptions
import com.kaiharimoto.mastertool.core.ai.crew.CrewHistory
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.crew.Claim
import com.kaiharimoto.mastertool.core.ai.crew.ClaimScope
import com.kaiharimoto.mastertool.core.ai.crew.CrewFailure
import java.util.Collections
import com.kaiharimoto.neue.platform.DiagnosticLog
import androidx.compose.runtime.mutableStateMapOf
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.CompletableDeferred
import androidx.compose.runtime.mutableStateListOf
import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.mastertool.core.ai.HeldBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.cli.CliWeb
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.AgentRole
import kotlinx.serialization.json.JsonObject
import com.kaiharimoto.mastertool.core.ai.crew.ScopeTargets
import com.kaiharimoto.mastertool.core.ai.crew.ClaimBoard
import com.kaiharimoto.mastertool.core.ai.crew.Claims
import com.kaiharimoto.mastertool.core.ai.crew.CrewBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.neue.ai.Confirm
import com.kaiharimoto.mastertool.core.ai.crew.CrewBounds
import com.kaiharimoto.mastertool.core.ai.crew.CrewEngine
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewFold
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.CrewView
import com.kaiharimoto.mastertool.core.ai.crew.ConsultBrief
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.crew.Routes
import com.kaiharimoto.mastertool.core.ai.crew.Route
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder
import com.kaiharimoto.mastertool.core.async.Awake
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.AiDesk
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.resumeRoot
import com.kaiharimoto.neue.ai.rootCutOff
import com.kaiharimoto.neue.ai.listModelsOf
import com.kaiharimoto.neue.ai.budgetFor
import com.kaiharimoto.neue.ai.closeBackend
import com.kaiharimoto.neue.ai.heldNow
import com.kaiharimoto.neue.ai.heldToSettings
import com.kaiharimoto.neue.ai.newBackend
import com.kaiharimoto.neue.ai.ownMcp
import com.kaiharimoto.neue.ai.runsAsCli
import com.kaiharimoto.neue.ai.tracedFor
import com.kaiharimoto.neue.sync.SyncStores
import java.io.File
import java.util.UUID
import kotlin.coroutines.AbstractCoroutineContextElement
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.takeWhile
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.Json
import kotlinx.serialization.builtins.ListSerializer
import java.util.concurrent.ConcurrentHashMap

/**
 * One agent of a crew at work, carried in its coroutine's context (as [com.kaiharimoto.neue.ai.course.StudyRun] is for a
 * study's step): the host answers its tool calls for it — its role's tools alone, under the person's tiers, never touching
 * the panel's status, face or Chessy's copies — and the crew's tools know who is asking. [mode] is the conversation's that
 * started the crew: its bars hold for its agents too (O.1's review: a scout of a first-principles run could reach the web).
 */
class CrewRun(
    val crew: String,
    val task: String,
    val role: AgentRole,
    val mode: String,
    /**
     * The connection its calls are judged on (O.3c's review): its route's, with a ceiling no looser than the one its run
     * began on. Null for a run that is no agent's (a course study's step).
     */
    val connection: AiConnection? = null,
    /**
     * Its own conversation so far (the review of 7e31419e): what its numbers are judged against — never the panel's, which
     * it never saw. Empty for a run that is no agent's.
     */
    val evidence: () -> List<ChatTurn> = { emptyList() },
    /** A run that is the app's own task (a study as a crew): each model round's use reported to its task. */
    val spent: (suspend (Usage) -> Unit)? = null,
) : AbstractCoroutineContextElement(Key) {
    /** How the person is told who asks: "t2, a scout". */
    val label: String get() = "$task, a ${role.name}"

    companion object Key : CoroutineContext.Key<CrewRun>
}

/**
 * Ai's crews (Phase O, O.1; `docs/phases/O.md`): one [CrewEngine] a conversation, its tasks each their own conversation on
 * their own backend — on a plan's command-line app, their own process with a tool server serving only their role's tools.
 * The engine is the supervisor's code (limits, lanes, the log); this builds each task's model and tools, and keeps the log
 * as `<data>/ai/crews/<conversation>/log-<started>.jsonl`, one file a run of the app, on this device only. Runs are the
 * desk's (kai, 2026-11-30).
 */
class Crews(private val ai: AiState) {
    private val work = Background.scope("Ai's crews", Dispatchers.Default)
    // One thread for every file a crew writes, so writes land in the order they were made — a write waited for (a call's
    // turn, before the call runs) included.
    private val files = Dispatchers.IO.limitedParallelism(1)
    private val writer = Background.scope("Ai's crew logs", files)
    private val engines = HashMap<String, CrewEngine>()

    /**
     * Raised by [forget]: a crew or a task begun before it writes nothing after it, so a forgotten Ai leaves no log or
     * transcript behind to be taken up again (the review of W.2a: Forget everything).
     */
    @Volatile private var era = 0

    /** Held while the panel's crews are written or cleared, so Forget's clear is the last word. */
    private val shownLock = Any()
    private val asking = Mutex()
    /** The engines' bounds; a test shortens the stall watch. */
    internal var bounds = CrewBounds()

    /** Each conversation's crew as it stands, for the panel; written on the main thread as the log grows. */
    val shown = mutableStateMapOf<String, CrewSnapshot>()

    /** Agents run here: the desktop app. */
    val here: Boolean get() = AiDesk.canRunCli

    /** [conversation]'s crew, begun on first use: a log file of its own for this run of the app. */
    fun of(conversation: String): CrewEngine = synchronized(engines) { engines.getOrPut(conversation) { opened(conversation) } }

    /**
     * [conversation]'s crew as its latest log leaves it, continued in that same file — or a new crew in a new file when there
     * is none or its run is over (O.2b; the review of 81dc8074, 4). A crew only ever writes the file it was opened with, so
     * every task's spawn is in the file its later entries are: an earlier file is an earlier crew (an older build began one
     * a run of the app), never a part of this one, and is read as its own.
     */
    private fun opened(conversation: String): CrewEngine {
        val file = latestLog(conversation)
        val history = file?.let { f -> runCatching { CrewLog.read(f.readText()) }.getOrNull() }.orEmpty()
        val was = CrewFold.fold(history, live = true)
        return if (file == null || history.isEmpty() || was.over) engine(conversation, null) else engine(conversation, was.profile, history, file)
    }

    /** The latest by the time in its name, as a number: a name is not ordered as text once its digits differ in count. */
    private fun latestLog(conversation: String): File? =
        dirOf(conversation).listFiles().orEmpty().filter { it.name.startsWith("log-") && it.name.endsWith(".jsonl") }
            .maxByOrNull { it.name.removePrefix("log-").removeSuffix(".jsonl").toLongOrNull() ?: -1L }

    /**
     * [conversation]'s crew as it stands: the open one, or as its latest log leaves it, which [of] would begin anew once its run is
     * over. Null when it has none; throws when its log is there and does not read.
     */
    internal fun left(conversation: String): CrewSnapshot? =
        synchronized(engines) { engines[conversation] }?.snapshot()
            ?: latestLog(conversation)?.let { f -> CrewFold.fold(CrewLog.read(f.readText()), live = true) }

    /**
     * The providers of the connections [conversation]'s tasks began on, [task]'s alone when it is given: a task taken up again
     * runs there ([resume]), whatever the panel and the routes use now. Read from its log while the crew is not open.
     */
    fun providersBegunOn(conversation: String, task: String? = null): List<String> {
        val crew = runCatching { left(conversation) }.getOrNull()
        val ids = crew?.tasks.orEmpty().filter { task == null || it.id == task }.map { it.lane.substringAfter(':', "") }.toSet()
        return ai.prefs.connections.filter { it.id in ids }.map { it.provider }.distinct()
    }

    /**
     * A crew the person started (O.2): [conversation]'s, under [profile] and its budget, held by the engine. It replaces
     * any crew the conversation had; the person's start dialog is the only caller.
     */
    fun begin(conversation: String, profile: RunProfile): CrewEngine {
        stop(conversation)
        // What the last crew wrote and the person left undecided is kept as it stands (O.4c), and said so in the review.
        reviews.settle(conversation)
        // The crew it replaces stops its clock too, or it would run to its budget and stop in the old log.
        synchronized(engines) { engines[conversation] }?.close()
        val engine = engine(conversation, profile.sanitised())
        synchronized(engines) { engines[conversation] = engine }
        return engine
    }

    /**
     * [conversation]'s finished crews from the person's other devices (O.5d): shown as history, read-only — never this
     * device's own, never resumed, reviewed or put in any prompt.
     */
    fun elsewhere(conversation: String): List<CrewHistory> {
        val dir = File(ai.files.root, CrewHistory.dir(conversation))
        val mine = dirOf(conversation).listFiles().orEmpty().map { it.name.removeSuffix(".jsonl") }.toSet()
        return dir.listFiles().orEmpty().filter { it.isFile && it.name.endsWith(".json") && it.name.removeSuffix(".json") !in mine }
            .mapNotNull { f -> runCatching { CrewHistory.read(f.readText()) }.getOrNull() }
            .sortedBy { it.endedAt }
    }

    /** The crew-wide review (O.4c): each write an agent made, with its undo. */
    val reviews = CrewReviews(ai)

    private fun dirOf(conversation: String) = File(File(ai.files.root, CrewLog.FOLDER), AiMemory.safeId(conversation))

    /** A task's transcript (O.2b): its conversation as it stood after its latest turn, on this device only. */
    private fun transcriptOf(conversation: String, task: String) = File(File(dirOf(conversation), AiMemory.safeId(task)), TRANSCRIPT)

    /**
     * [conversation]'s crew as the app left it, taken up again (O.2b): when no crew of it is in memory and its latest log has
     * tasks the app closed under, the crew is read back — those tasks stopped, a Go on beside each — and, when its profile
     * says so, they go on by themselves. Its budget and its question, stop or end hold as the log says.
     */
    private var reopened = false

    /** Done once what the app closed under has been taken up again ([reopen]). */
    internal val takenUp = CompletableDeferred<Unit>()

    /**
     * At launch (REDTEAM R2): every crew started under a profile whose newest log is not over, begun within
     * [REOPEN_WINDOW_MS], is restored as [restore] restores it — its stopped tasks going on by themselves when the profile
     * says so — so an update or a crash in the night never leaves a crew dead until the person opens its conversation. Once
     * a run of the app; off the frame thread for the reading.
     */
    fun reopen(now: Long = System.currentTimeMillis()) {
        if (!here || reopened) return
        reopened = true
        work.launch {
            try {
                val found = File(ai.files.root, CrewLog.FOLDER).listFiles().orEmpty().filter { it.isDirectory }.mapNotNull { d ->
                    val f = d.listFiles().orEmpty().filter { it.name.startsWith("log-") && it.name.endsWith(".jsonl") }
                        .maxByOrNull { it.name.removePrefix("log-").removeSuffix(".jsonl").toLongOrNull() ?: -1L } ?: return@mapNotNull null
                    val began = f.name.removePrefix("log-").removeSuffix(".jsonl").toLongOrNull() ?: f.lastModified()
                    if (now - began > REOPEN_WINDOW_MS) return@mapNotNull null
                    val was = runCatching { CrewFold.fold(CrewLog.read(f.readText()), live = true) }.getOrNull() ?: return@mapNotNull null
                    d.name.takeIf { !was.over && was.profile != null && was.tasks.any { !it.state.ended || it.state == TaskState.STOPPED } }
                }
                withContext(Dispatchers.Main) {
                    found.forEach { c ->
                        if (synchronized(engines) { c in engines }) return@forEach
                        DiagnosticLog.event("crew $c taken up again at launch")
                        restore(c)
                        ai.h.operator.tell(OperatorInbox.NOTICE, "swarm $c was taken up again at launch (it was working when the app closed)", listOf("crew:$c"))
                    }
                }
            } finally {
                takenUp.complete(Unit)
            }
        }
    }

    fun restore(conversation: String) {
        if (!here) return
        val engine = of(conversation)
        val goesOn = profileOf(conversation)?.resume == true
        val cutOff = ai.rootCutOff(conversation)
        work.launch {
            // Before its agents go on, which may be done in a moment: the root is owed its own turn (B457). And where they wait for
            // the person's Go on, too: their reports are its to join, whoever has them go on (B752).
            if (cutOff == true) engine.takenUp(cutOff = true)
            val stopped = engine.snapshot().tasks.filter { it.state == TaskState.STOPPED && it.resumable }
            if (goesOn) stopped.forEach { resume(conversation, it.id) }
            // One that waits for the person's Go on is not over, though its root had answered.
            if (cutOff == false && (goesOn || stopped.isEmpty())) engine.takenUp(cutOff = false)
        }
        // Its root was cut off too (G1): cued to carry on when it is the panel's and idle, else Claude is told.
        if (!engine.ended) ai.resumeRoot(conversation)
    }

    /**
     * Takes up again a stopped task of [conversation]'s crew (O.2b): on the connection it began on — never another; if that
     * connection is gone it stays stopped and says why — under the person's tiers as they are now. Why not, or null.
     */
    suspend fun resume(conversation: String, task: String): String? {
        val engine = synchronized(engines) { engines[conversation] } ?: return "That swarm is not open."
        val v = engine.snapshot().task(task) ?: return "There is no task $task in this swarm."
        val id = v.lane.substringAfter(':', "")
        val connection = ai.prefs.connections.firstOrNull { it.id == id }
            ?: return "$task began on a connection that is gone: it stays stopped. Start a new swarm to do the work again."
        // Its transcript must be read whole, or it would start again from its brief and run its calls again: refused, for good.
        if (v.state == TaskState.STOPPED && v.resumable && withContext(files) { readTranscript(transcriptOf(conversation, task)) } == null) {
            engine.unresumable(task, "Its transcript could not be read: start it again as a new task.")
            return "$task's transcript could not be read: it cannot be taken up again. Start it again as a new task."
        }
        val held = ai.session?.takeIf { it.id == conversation } ?: ai.stored(conversation)
        // Whose limit it began under can no longer be read: never taken up under its route's alone (B452).
        leftBehind(held)?.let { return "$task: $it" }
        val mode = held?.mode ?: AiSession.MODE_CHAT
        // On the model it began on (O.3c), never a newer one its route resolves to now.
        val began = if (v.model.isBlank() || v.model == connection.model) connection else connection.copy(model = v.model)
        // Judged as it was when it began: its route's limit never loosens that of the connection its conversation is held on.
        val limit = held?.connection?.let { on -> ai.prefs.connections.firstOrNull { it.id == on } }?.ceiling
        val judgedOn = if (limit == null) began else began.copy(ceiling = began.ceiling.with(limit))
        return engine.resume(task, Roles.named(v.role)) { w -> run(w, conversation, began, mode, resumed = true, judgedOn = judgedOn) }
    }

    /** Why no agent of [held]'s swarm may be taken up again, for its row: the connection the conversation is held on is gone. */
    fun leftBehind(held: AiSession?): String? =
        if (held?.connection.isNullOrBlank() || ai.prefs.connections.any { it.id == held?.connection }) null
        else "it cannot go on, because the connection this conversation was on has been removed. Start a new swarm to do the work again."

    /** The profile [conversation]'s crew runs under, or null for the panel's own scouts (the person's tiers alone). */
    fun profileOf(conversation: String?): RunProfile? = conversation?.let { synchronized(engines) { profiles[it] } }

    /** The conversations whose crews the person started on the deck [deckId] and no other, and that have not ended. */
    internal fun studying(deckId: String): Set<String> =
        synchronized(engines) { profiles.filter { (id, p) -> p.studies(deckId) && engines[id]?.ended == false }.keys.toSet() }

    private val profiles = HashMap<String, RunProfile>()

    /**
     * Whether what [conversation] writes waits for the person's Keep, now or by what is kept of it: its root read from outside,
     * or a crew of it ran under a profile. A record or a log that cannot be read says so too. Reads files.
     */
    internal fun heldToKeep(conversation: String): Boolean {
        if (profileOf(conversation) != null || reviews.outsideOf(conversation, CrewEntry.ROOT).isNotEmpty()) return true
        val logs = dirOf(conversation).listFiles().orEmpty().filter { it.name.startsWith("log-") && it.name.endsWith(".jsonl") }
        // The profile is a log's first entry.
        return logs.any { f ->
            val first = runCatching { f.useLines { it.firstOrNull() } }.getOrNull().orEmpty()
            CrewLog.read(first).firstOrNull()?.let { it.kind == CrewEntry.PROFILE } ?: true
        }
    }

    /** [conversation]'s crew when the person started it under a profile, else null. */
    fun budgeted(conversation: String): CrewEngine? =
        synchronized(engines) { if (conversation in profiles) engines[conversation] else null }?.takeIf { !it.ended }

    /** The root's model call, counted against its crew's budget when it has one (O.2), before the root's next tool. */
    suspend fun rootSpent(conversation: String?, u: Usage, connection: AiConnection) {
        val engine = conversation?.let { budgeted(it) } ?: return
        engine.rootSpent(priced(u, connection))
    }

    /** What was handed over to be written so far, for the app that closes to wait for: a Stop of a moment ago is not to be undone by its next launch. */
    internal fun written(): Job = writer.launch { }

    /** The root begins an answer: its time is the crew's working time (O.2b). */
    suspend fun rootBusy(conversation: String?) {
        conversation?.let { budgeted(it) }?.rootBusy()
    }

    /** The supervisor's look at each conversation's root that is still to come; an answer that begins takes it away (B1301). */
    internal val looks = ConcurrentHashMap<String, Any>()

    /** The conversations whose root waits for its provider ([CrewCarryOn.WAIT_MS]), and until when. */
    internal val waits = mutableStateMapOf<String, Long>()

    /** How long that is; a test's is shorter. */
    internal var waitMs = CrewCarryOn.WAIT_MS

    /** How many waits each has made with no answer of its provider's between them; and how many end its run, fewer in a test. */
    internal val waitsInRow = ConcurrentHashMap<String, Int>()
    internal var waitsMost = CrewCarryOn.WAITS_MOST

    /** An answer began in [conversation], or its run is over: the look to come lets go. */
    internal fun letsLook(conversation: String) {
        looks.remove(conversation)
        waits.remove(conversation)
    }

    /** The root's answer is done: the crew's run ends once no agent works. */
    /** [conversation]'s root answered and nothing cues it again; [why] is why its run ended (G1), kept in the crew's log. */
    fun rootDone(conversation: String?, why: String? = null) {
        conversation?.let {
            letsLook(it)
            waitsInRow.remove(it)
            // What the supervisor remembers of its cues is this run's.
            ai.carryMemos.remove(it)
        }
        val engine = conversation?.let { budgeted(it) } ?: return
        // The root's last words are on the disk before the log says that it is done (B474): an app ended between the two would
        // take the run for over and never ask for them again. The log's one thread is held, or a later line would go first.
        writer.launch { runBlocking { withTimeoutOrNull(SAVES_MS) { ai.saved() } } }
        work.launch { engine.rootDone(why) }
    }

    private fun engine(conversation: String, profile: RunProfile?, history: List<CrewEntry> = emptyList(), into: File? = null): CrewEngine {
        val dir = dirOf(conversation)
        // A crew taken up again keeps writing the log it was read from: one log, one crew.
        val file = into ?: File(dir, CrewLog.file(System.currentTimeMillis()))
        val mine = era
        synchronized(engines) { if (profile != null) profiles[conversation] = profile else profiles.remove(conversation) }
        // The profile's depth and agents at once, within the engine's own bounds (O.2a's review, 6).
        val held = if (profile == null) bounds else bounds.copy(depth = minOf(bounds.depth, profile.depth))
        val engine = CrewEngine(
            conversation,
            work,
            held,
            now = System::currentTimeMillis,
            persist = { e -> writer.launch { if (era == mine) { dir.mkdirs(); file.appendText(CrewLog.line(e) + "\n") } } },
            atOnce = { lane -> if (lane == CHECKS || lane == SLEEPS || lane == STUDIES) 1 else minOf(if (lane.startsWith(CLI)) bounds.atOnceCli else bounds.atOnceApi, profile?.parallel ?: Int.MAX_VALUE) },
            // No plan reader exists yet (PlanUsage): a plan budget cannot be started, and reads as spent if it were.
            budget = profile?.let { CrewBudget(it.budget, System.currentTimeMillis(), planAtStart = null) },
            planNow = { null },
            ask = { q ->
                asking {
                    withContext(Dispatchers.Main) { ai.ask(Confirm("Go on with the swarm?", q + "\n\nWhat a run used is never refunded.", action = BUDGET_ACTION)) }
                }
            },
            profile = profile,
            history = history,
            board = board,
        )
        // Checked and written under one lock with forget's clear: an old crew never writes the panel after Forget.
        ai.scope.launch {
            var kept: CrewHistory? = null
            // Every task's end and the crew's own, said in the diagnostic log once each (2026-12, kai: an overnight crew
            // "failed part way and I don't know why"): names and reasons only, never a word of the conversation.
            // What an earlier run of the app already said (a crew taken up from its log) is not said again.
            val before = CrewFold.fold(history)
            val told = before.tasks.filter { it.state.ended }.map { it.id }.toHashSet()
            var crewTold = before.over || before.limit != null
            engine.entries.takeWhile { era == mine }.collect { f ->
                val folded = CrewFold.fold(f)
                synchronized(shownLock) { if (era == mine) shown[conversation] = folded }
                if (era == mine) crewTold = tellEnds(conversation, folded, told, crewTold)
                // Finished, it is history the person's other devices may show (O.5d): its asks and reports, read-only there.
                val history = CrewHistory.of(conversation, file.name.removeSuffix(".jsonl"), folded, System.currentTimeMillis())
                if (history != null && history.tasks != kept?.tasks) {
                    kept = history
                    writer.launch { if (era == mine) ai.files.write(CrewHistory.path(conversation, history.run), CrewHistory.write(history)) }
                }
            }
        }
        return engine
    }

    /**
     * Starts [role] for [caller] (an agent of a crew, or the panel's conversation when null) with [brief]; the conversation's
     * own connection, the one its run began on, is the agents' too, and its mode's bars are theirs.
     */
    suspend fun spawn(
        caller: CrewRun?,
        conversation: String,
        role: AgentRole?,
        brief: String,
        steps: Int?,
        mode: String? = null,
        connection: AiConnection? = null,
        /** O.4b: what a worker may write, inside the crew's scope ([ClaimScope.spawnRefusal]); never `ui`. */
        claims: List<Claim> = emptyList(),
        waitClaims: Boolean = true,
        /**
         * A Heavy Swarm campaign's step (`X.md` §9): [connection] is the order's and stays; the step's pinned model (blank for
         * none) wins over the route's ([Routes.inCampaign]). Null everywhere else.
         */
        campaignPin: String? = null,
    ): CrewEngine.Spawned {
        ClaimScope.spawnRefusal(claims, profileOf(conversation))?.let { return CrewEngine.Spawned(refused = it) }
        // A schedule's run names its own mode and connection: it is never the panel's conversation.
        val panel = connection ?: ai.runConnection ?: ai.prefs.connection ?: return CrewEngine.Spawned(refused = "No connection is set up.")
        // Its route (O.3c): the panel's by default; a preset or the person's own resolved now, said on its spawn.
        val routed = if (campaignPin != null) route(role, panel, campaignPin) else route(role, panel)
        val to = routed as? Routes.Resolved.To ?: return CrewEngine.Spawned(refused = (routed as Routes.Resolved.Not).why)
        val on = if (to.model == to.connection.model) to.connection else to.connection.copy(model = to.model)
        val lane = (if (runsAsCli(on)) CLI else API) + on.id
        val runMode = mode ?: caller?.mode ?: ai.session?.mode ?: AiSession.MODE_CHAT
        val parent = caller?.task ?: CrewEntry.ROOT
        return of(conversation).spawn(parent, caller?.role, role, brief, steps, lane, model = to.model, claims = claims, waitClaims = waitClaims) { w ->
            // Its brief is its starter's words: what the starter had read from outside, the root's included, is the agent's too
            // (REDTEAM X2, S5) — taken as it begins, so it holds everything the starter read before the brief was sent.
            withContext(Dispatchers.IO) { reviews.inherit(conversation, w.task, listOf(parent)) }
            run(w, conversation, on, runMode, effort = to.effort.ifBlank { null }, judgedOn = on.copy(ceiling = on.ceiling.with(panel.ceiling)))
        }
    }

    /**
     * [role]'s route resolved now (O.3c), with [panel] as the panel's connection. The default, "Same as the panel", is
     * [panel] itself, unchanged. A family is resolved against the connection's live list, read once a run of the app.
     */
    internal suspend fun route(role: AgentRole?, panel: AiConnection, campaignPin: String? = null): Routes.Resolved {
        // Each device its own connection for a role (the review of the brain's finish); the synced route keeps the rest.
        val own = role?.let { Routes.onDevice(Routes.routeFor(ai.prefs.routes, it.name), it.name, ai.prefs.routeConnections) } ?: Route()
        // Inside a campaign the order's connection stands, and its step's pin wins (the provider mix).
        val route = if (campaignPin != null) Routes.inCampaign(own, panel, campaignPin) else own
        // A family is read off its connection's list, fetched first (the network, so before resolving).
        val target = if (route.connection.isBlank()) panel else ai.prefs.connections.firstOrNull { it.id == route.connection }
        val list = if (route.family.isNotBlank() && target != null) liveModels(target) else null
        return Routes.resolve(route, ai.prefs.connections, panel) { c -> live[c.id] ?: list?.takeIf { c.id == target?.id } }
    }

    /** Each connection's models as its provider listed them this run of the app: what a family resolves against. */
    private val live = java.util.concurrent.ConcurrentHashMap<String, List<String>>()

    /** A test's stand-in for the provider's list; never set in the app. */
    internal var listModelsFor: (suspend (AiConnection) -> List<String>?)? = null

    /** [c]'s models read from its provider, kept for this run of the app; null when it cannot be read (a plan's app, the network). */
    suspend fun liveModels(c: AiConnection): List<String>? {
        live[c.id]?.let { return it }
        val got = listModelsFor?.invoke(c) ?: ai.listModelsOf(c)
        return got?.takeIf { it.isNotEmpty() }?.also { live[c.id] = it }
    }

    /** What every crew's tasks may hold one at a time (O.2c): across crews, since the study's browser is the app's one. */
    val claims = Claims()

    /**
     * Who writes what now (O.4a, `O.md` §8.5): one write claim a resource across every crew and the app's own learning jobs
     * (a sleep holds `brain:<deck>`); reads never block.
     */
    val board = ClaimBoard(
        alive = { holder -> holderAlive(holder) },
        // A leaked claim (its holder ended without letting go) is released by the board and said in the diagnostic log.
        onLeak = { holder -> DiagnosticLog.note("crews", "a claim held by $holder was let go: its holder had ended") },
    )

    /** The app's own learning jobs on the board now (Sleep's `sleep/<deck>#n`): alive while their job runs. */
    val jobsAlive: MutableSet<String> = Collections.synchronizedSet(HashSet())

    /** Whether [holder] is still at work: a crew's task not yet ended, or a learning job running. */
    private fun holderAlive(holder: String): Boolean {
        // The app's own jobs (a sleep, a course study, an exam) say they are alive by being in [jobsAlive] while they run:
        // never read as a crew's task, which would find no crew and let a running study's claims go (h2b's fix).
        if (holder in jobsAlive) return true
        if (JOB_HOLDERS.any { holder.startsWith(it) }) return false
        val crew = holder.substringBeforeLast('/')
        val task = holder.substringAfterLast('/')
        val engine = synchronized(engines) { engines[crew] } ?: return false
        val v = engine.snapshot().task(task) ?: return false
        return v.state == TaskState.QUEUED || v.state == TaskState.RUNNING
    }

    /** A task's name as a claim holder: unique across crews, since t1 is in every crew. */
    private fun claimant(conversation: String, task: String) = "$conversation/$task"

    /** Whether [name] drives the study's browser: the browser's tools and the course's, which read pages through it. */
    fun drivesBrowser(name: String): Boolean =
        name.startsWith("browser_") || ScopeTargets.of(name, JsonObject(emptyMap()), null, null) == listOf(ScopeTargets.COURSE)

    /**
     * The app's own work run as a task of [conversation]'s crew (W.2a: a check): code, no model — seen in the crew's block,
     * stopped by Stop, counted on its clock — in a lane of its own, one at a time. Waited for; its words, or why not.
     */
    suspend fun codeTask(
        conversation: String,
        caller: CrewRun?,
        brief: String,
        /** O.5a: a check is a checker's, in the checks' lane; a sleep a sleeper's, in a lane of its own, so neither waits on the other. */
        role: AgentRole = Roles.CHECKER,
        work: suspend () -> String,
    ): Result<String> = runCatching {
        val crew = of(conversation)
        val lane = when (role) {
            Roles.SLEEPER -> SLEEPS
            Roles.JUDGE -> SHOOTOUT
            Roles.SEAT -> MATCHES
            else -> CHECKS
        }
        // Off the main thread (the review of 46658159: a seat's whole model loop ran there, the window's own thread). Work
        // that reads the app's state where it lives says so at its call: the check asks for the main thread itself.
        val s = crew.spawn(caller?.task ?: CrewEntry.ROOT, caller?.role, role, brief, 1, lane) { CrewEngine.Outcome(withContext(Dispatchers.Default) { work() }) }
        val id = s.task ?: error(s.refused ?: "It could not start.")
        // Stopped from outside (a seat's cue past its time, O.5c): the task stops with it, never left running unwatched.
        val v = try {
            crew.wait(listOf(id), all = true, timeoutMs = DELEGATE_WAIT, waiter = caller?.task ?: CrewEntry.ROOT).single()
        } catch (c: kotlinx.coroutines.CancellationException) {
            crew.cancel(listOf(id))
            throw c
        }
        when (v.state) {
            TaskState.DONE -> v.report
            TaskState.FAILED -> error(v.why.ifBlank { "The check failed." })
            TaskState.CANCELLED, TaskState.STOPPED -> error("The check was stopped.")
            else -> {
                crew.cancel(listOf(id))
                error("The check took too long and was stopped.")
            }
        }
    }

    /**
     * A course study as one task of its own crew (h2b, `O.md` §14.31; behind `AiPrefs.studyAsCrew`): the crew [studyCrew]
     * begun under [profile] — its deck and its course — and one [Roles.STUDENT] task that holds the study's [claims] on the
     * board as their one holder (checklist 2) and the study's browser for its run (5), released as it ends. [body] runs in
     * the task with its [CrewRun] in the context, so every step's calls are judged by the crew too. Null when it ran; why
     * not when its claims are another's. What [body] threw is thrown again here; stopped from the crew, a cancellation.
     */
    suspend fun studyTask(course: String, profile: RunProfile, claims: List<Claim>, brief: String, body: suspend () -> Unit): String? {
        val conversation = studyCrew(course)
        val crew = begin(conversation, profile)
        var thrown: Throwable? = null
        val s = crew.spawn(CrewEntry.ROOT, null, Roles.STUDENT, brief, 1, STUDIES, claims = claims, waitClaims = false) { w ->
            val me = claimant(conversation, w.task)
            try {
                this.claims.take(Claims.BROWSER, me)
                // The whole study is the task's one long call (the review of 46658159): a study waits between its steps — its
                // pace, a limit waited out — and the stall watch, which never ends a task while a call of it works, ended
                // every one at ten minutes. Its own Stop and limits bound it; each round's use is the task's (`spent`).
                w.tool {
                    withContext(CrewRun(conversation, w.task, Roles.STUDENT, AiSession.MODE_COURSE, spent = { u -> w.spent(u) })) { body() }
                }
                CrewEngine.Outcome("The study's run ended.")
            } catch (c: kotlinx.coroutines.CancellationException) {
                throw c
            } catch (t: Throwable) {
                thrown = t
                CrewEngine.Outcome("", failed = t.message ?: t::class.simpleName.orEmpty())
            } finally {
                withContext(NonCancellable) { this@Crews.claims.releaseAll(me) }
            }
        }
        val id = s.task ?: return s.refused ?: "it could not start"
        val v = try {
            crew.wait(listOf(id), all = true, timeoutMs = Long.MAX_VALUE).single()
        } catch (c: kotlinx.coroutines.CancellationException) {
            withContext(NonCancellable) { crew.cancel(listOf(id)) }
            throw c
        }
        thrown?.let { throw it }
        if (v.state == TaskState.CANCELLED || v.state == TaskState.STOPPED) throw kotlinx.coroutines.CancellationException("The study was stopped from its swarm.")
        // Ended by the crew itself (stalled, its budget, its limits): said, never read as a study that ran.
        if (v.state == TaskState.FAILED) error("The study's swarm ended it: ${v.why.ifBlank { "it failed" }}")
        if (v.state != TaskState.DONE) error("The study's swarm task ended as ${v.state.name.lowercase()}.")
        return null
    }

    /** Whether any agent of [conversation]'s crew works now. */
    fun working(conversation: String): Boolean = synchronized(engines) { engines[conversation] }?.snapshot()?.active?.isNotEmpty() == true

    /** Standing schedules on this desk (O.2c). */
    val schedules by lazy { CrewSchedules(ai, this) }

    /**
     * The Questions tray (O.2b): an agent's call that needs the person's yes, waiting for it. Its own list — never the one
     * card slot the panel's Confirm uses, so a row and a card never take each other's place.
     */
    // A row's words are vals, fixed when it is made: a phone's signed yes to its id is a yes to exactly these words
    // (the review of 4759b373). A changed question is a new row with a new id, never an edit of this one.
    class TrayRow(val conversation: String, val task: String, val who: String, val title: String, val detail: String) {
        /** How a paired phone names this question when it answers (O.3e). */
        val id: String = UUID.randomUUID().toString()

        internal val answer = CompletableDeferred<Boolean>()
        fun reply(yes: Boolean) = answer.complete(yes)
    }

    val tray = mutableStateListOf<TrayRow>()

    /**
     * A crew's agent's question that needs the person's yes, asked as its profile says (O.2b): WAIT, in the Questions tray;
     * PARENT, to the agent that started it (a yes from an agent never counts); ASSUME, answered no and said (`Assumptions`,
     * the crew's outcome lists it). Null when the person said yes; else what the agent is told. Every path that asks for a
     * crew goes through this — the host and the effects request alike (the review of 46658159).
     */
    suspend fun ask(agent: CrewRun, tool: String, title: String, detail: String): String? =
        when (profileOf(agent.crew)?.asks ?: RunProfile.ASSUME) {
            RunProfile.WAIT -> if (askInTray(agent, title, detail)) null else ToolTiers.DENIED
            RunProfile.PARENT -> {
                val parent = of(agent.crew).snapshot().task(agent.task)?.parent ?: CrewEntry.ROOT
                of(agent.crew).send(agent.task, parent, "${agent.label} would $tool: $title. It needs the person's yes, which no agent can give.")
                "Not done: $tool needs the person's yes. Your question went to the agent that started you; a yes from an agent does not count. Say in your report what you would do and why."
            }
            else -> Assumptions.assumedNo(tool, title)
        }

    /**
     * Asks the person in the tray for [agent]'s call, the task parked meanwhile (its wait not working time): true for yes.
     * A task stopped while it waits leaves the tray.
     */
    suspend fun askInTray(agent: CrewRun, title: String, detail: String): Boolean {
        val engine = synchronized(engines) { engines[agent.crew] } ?: return false
        val row = TrayRow(agent.crew, agent.task, agent.label, title, detail)
        engine.waiting(agent.task, title)
        withContext(Dispatchers.Main) { tray += row }
        // The question is a model's words: quoted, one line (the review of G2, 15).
        ai.h.operator.tell(OperatorInbox.QUESTION, "${agent.label} asks: ${OneLine.quoted(title)} (tray row ${row.id})", listOf("crew:${agent.crew}", "task:${agent.crew}/${agent.task}"))
        var yes = false
        try {
            // Under a profile a question never waits for ever (REDTEAM R5): unanswered for [TRAY_DEADLINE_MS], it is no — the
            // safe answer — and said so, in the log and to Claude at the desk. A crew no one watches never hangs on a question.
            val deadline = if (profileOf(agent.crew) != null) TRAY_DEADLINE_MS else null
            yes = if (deadline == null) row.answer.await() else Awake.until(deadline) { row.answer.await() } ?: run {
                val words = "No answer in ${deadline / 60_000} minutes to ${agent.label}'s question ${OneLine.quoted(title)}: taken as no."
                // The log may be sent to somebody, and the question names what it is about (B1040): Claude at the desk hears it whole.
                DiagnosticLog.event("crew ${agent.crew}: no answer in ${deadline / 60_000} minutes to a question of ${agent.label}: taken as no")
                ai.h.operator.tell(OperatorInbox.NOTICE, words, listOf("crew:${agent.crew}", "task:${agent.crew}/${agent.task}"))
                false
            }
        } finally {
            withContext(NonCancellable + Dispatchers.Main) { tray.remove(row) }
            withContext(NonCancellable) { engine.answered(agent.task, yes) }
        }
        return yes
    }

    /** A Confirm from an agent: one at a time, so two agents never write over each other's question. */
    suspend fun asking(question: suspend () -> Boolean): Boolean = asking.withLock { question() }

    /** Stops every agent of [conversation]'s crew: the person's Stop, a new conversation, another opened. */
    /**
     * Forget everything (the review of W.2a): every crew stopped and let go, nothing they write after this kept, and this
     * desk's schedules taken out of the synced list — the other desks' stay, or a sync would delete them everywhere. The
     * caller empties the folders after; the crews' folder is emptied again on the writing thread, behind any write already
     * under way. 1 where the list could not be written.
     */
    fun forget(): Int {
        synchronized(shownLock) {
            era++
            shown.clear()
        }
        val all = synchronized(engines) {
            engines.toMap().also {
                engines.clear()
                profiles.clear()
            }
        }
        all.values.forEach { e ->
            e.close()
            work.launch { e.cancelAll() }
        }
        synchronized(full) { full.clear() }
        reviews.forget(all.keys)
        val unkept = runCatching { schedules.forgetHere() }.onFailure { DiagnosticLog.event("the forgotten schedules could not be taken out: ${it::class.simpleName}") }.isFailure
        writer.launch { repeat(2) { runCatching { SyncStores.empty(File(ai.files.root, CrewLog.FOLDER)) } } }
        return if (unkept) 1 else 0
    }

    /**
     * Lets an ended crew go (Heavy Swarm, the X.2 review): its engine out of this run's memory once every task of it has
     * ended, so a campaign's many short crews do not pile up. Its log stays on disk; [of] reads it again if asked.
     */
    fun forgetCrew(conversation: String) {
        val e = synchronized(engines) { engines[conversation] } ?: return
        if (e.snapshot().tasks.any { it.state == TaskState.QUEUED || it.state == TaskState.RUNNING }) return
        synchronized(engines) {
            engines.remove(conversation)
            profiles.remove(conversation)
        }
        e.close()
    }

    fun stop(conversation: String?) {
        val engine = conversation?.let { synchronized(engines) { engines[it] } } ?: return
        work.launch { engine.cancelAll() }
        // Its root was to be cued in a moment, and nothing is past a Stop.
        if (looks.containsKey(conversation)) rootDone(conversation, CrewCarryOn.STOPPED)
    }

    /** Every crew stopped, whichever conversation began it, waiting tasks and all (Ai turned off, B1335): how many agents were at work. */
    fun stopAll(): Int {
        // Counted before they are looked for: a crew that begins now is either among them or finds that it was (B1407).
        stops.incrementAndGet()
        val open = synchronized(engines) { engines.toMap() }
        val working = open.filterValues { it.snapshot().active.isNotEmpty() }
        val agents = working.values.sumOf { it.snapshot().active.size }
        cutOff += working.keys
        open.keys.forEach(::stop)
        return agents
    }

    /** How often [stopAll] was asked: a unit begun before the last of them, whose crew came after it, does not go on. */
    internal val stops = java.util.concurrent.atomic.AtomicInteger()

    /** The crews [stopAll] cut off, until whoever waits for one has asked: their work is not done, nor stopped by the person. */
    private val cutOff: MutableSet<String> = ConcurrentHashMap.newKeySet()

    internal fun wasCutOff(conversation: String): Boolean = cutOff.remove(conversation)

    /** Whether [conversation]'s crew is open in the app (its engine built), for a stop or a resume to say so (REDTEAM R6). */
    fun has(conversation: String): Boolean = synchronized(engines) { conversation in engines }

    /** The conversations whose crews have a task at work now (REDTEAM R1). */
    val working: Set<String> get() = shown.filterValues { it.active.isNotEmpty() }.keys.toSet()

    /** Stops one agent of [conversation]'s crew, and those it started: the person's Stop on its row. */
    fun cancel(conversation: String?, task: String) {
        val engine = conversation?.let { synchronized(engines) { engines[it] } } ?: return
        work.launch { engine.cancel(listOf(task)) }
    }

    /**
     * `delegate` (1.0.47) as one scout, waited for: the same job on every connection now, a plan's command-line app
     * included (its turns held to the steps asked), and counted with the crew. As before: a failure is an error, never a
     * report, and a scout waited out is stopped, never left spending.
     */
    suspend fun delegate(conversation: String, task: String, steps: Int): Result<String> = runCatching {
        val s = spawn(null, conversation, Roles.SCOUT, "The job: " + task.trim(), steps)
        val id = s.task ?: error(s.refused ?: "The helper could not start.")
        val crew = of(conversation)
        val v = crew.wait(listOf(id), all = true, timeoutMs = DELEGATE_WAIT).single()
        when (v.state) {
            TaskState.DONE -> v.report.ifBlank { error("The helper came back without a report.") }
            TaskState.FAILED -> error(v.why.ifBlank { "The helper failed." })
            TaskState.CANCELLED, TaskState.STOPPED -> error("The helper was stopped.")
            else -> {
                crew.cancel(listOf(id))
                error("The helper took longer than ${DELEGATE_WAIT / 60_000} minutes and was stopped.")
            }
        }
    }

    /**
     * `consult` on the desk (O.3a): an advisor task of [conversation]'s crew, started by [caller] (the root when null) and
     * waited for. Each asking task has [RunProfile.consults] of them (the default without a profile), counted from the log;
     * like any task, it runs in its lane and its spend is the crew's budget's.
     */
    suspend fun consult(conversation: String, caller: CrewRun?, brief: String): Result<String> = runCatching {
        val asker = caller?.task ?: CrewEntry.ROOT
        val cap = profileOf(conversation)?.consults ?: ConsultBrief.DEFAULT_CAP
        val asked = of(conversation).snapshot().tasks.count { it.role == Roles.ADVISOR.name && it.parent == asker }
        if (asked >= cap) error("No more consults for this task: $asked of $cap were asked. Decide with what you have.")
        val s = spawn(caller, conversation, Roles.ADVISOR, brief, null)
        val id = s.task ?: error(s.refused ?: "The advisor could not start.")
        val crew = of(conversation)
        val v = crew.wait(listOf(id), all = true, timeoutMs = DELEGATE_WAIT).single()
        when (v.state) {
            TaskState.DONE -> v.report.ifBlank { error("The advisor came back without an answer.") }
            TaskState.FAILED -> error(v.why.ifBlank { "The advisor failed." })
            TaskState.CANCELLED, TaskState.STOPPED -> error("The advisor was stopped.")
            else -> {
                crew.cancel(listOf(id))
                error("The advisor took longer than ${DELEGATE_WAIT / 60_000} minutes and was stopped.")
            }
        }
    }

    /**
     * Says each newly ended task of [conversation]'s crew in the diagnostic log, and the crew's own end once (finished, or
     * stopped and why, with a note when it stopped short); [told] and the returned flag remember what was said.
     */
    private fun tellEnds(conversation: String, s: CrewSnapshot, told: MutableSet<String>, crewTold: Boolean): Boolean {
        s.tasks.filter { it.state.ended && told.add(it.id) }.forEach { t ->
            val on = laneConnection(t.lane)
            val line = CrewEnds.taskLine(conversation, t, on?.provider ?: t.lane.substringBefore(':'), on?.model.orEmpty())
            DiagnosticLog.event(line)
            // Claude at the desk hears a task that ended short of done (REDTEAM S4a): the typed end, never a model's words.
            if (t.state != TaskState.DONE) ai.h.operator.tell(OperatorInbox.TASK_ENDED, line, listOf("crew:$conversation", "task:$conversation/${t.id}"))
        }
        val ending = s.over || s.limit != null
        if (!ending || crewTold) return crewTold
        DiagnosticLog.event(CrewEnds.crewLine(conversation, s))
        ai.h.operator.tell(OperatorInbox.CREW_ENDED, CrewEnds.crewLine(conversation, s), listOf("crew:$conversation"))
        CrewEnds.stopped(s)?.let { why -> ai.h.neue.note = com.kaiharimoto.neue.Note("The swarm stopped: $why") }
        return true
    }

    /** The connection a task's lane names (`cli:<id>`, `api:<id>`), if it is one of the person's. */
    private fun laneConnection(lane: String): AiConnection? =
        lane.substringAfter(':', "").takeIf { it.isNotEmpty() }?.let { id -> ai.prefs.connections.firstOrNull { it.id == id } }

    /** One agent's work: its own backend, its role's tools as the person's tiers and its crew's mode allow them, the loop, its report. */
    private suspend fun run(
        w: CrewEngine.Work,
        conversation: String,
        connection: AiConnection,
        mode: String,
        resumed: Boolean = false,
        effort: String? = null,
        judgedOn: AiConnection = connection,
    ): CrewEngine.Outcome {
        // What the agent has heard so far, its own transcript as it grows: the sources its numbers are judged against.
        val heard = Collections.synchronizedList(mutableListOf<ChatTurn>())
        val crewRun = CrewRun(conversation, w.task, w.role, mode, judgedOn, evidence = { synchronized(heard) { heard.toList() } })
        val barred = AiTools.barredIn(mode)
        val profile = profileOf(conversation)
        // Under a profile (O.2) a tool is offered only where every tier it needs is not Off under it: the profile is stricter
        // than the person's settings, never looser (RunProfile.policy).
        // Judged on the stricter of its route's ceiling and its run's (O.3c's review): offered and answered alike.
        val offered: List<ToolSpec> = ToolTiers.offered(ai.tools.filter { it.name in w.role.tools && it.name !in barred }, ai.prefs, judgedOn)
            .filter { spec -> profile == null || ToolTiers.tiersOf(spec, null).none { t -> profile.policy(t, ai.prefs, judgedOn) == TierPrefs.OFF } }
            // Nothing from outside the app (IMPROVEMENTS #74): no tool that brings outside words in, whatever its tier.
            .filter { spec -> profile?.barsOutside(spec.name) != true }
        val names = offered.map { it.name }.toSet()
        val system = PromptBuilder.helper(ai.name, ai.files.soul(ai.name)) + "\n\n" + w.role.instructions
        // The provider's own web only where the mode allows the web at all (first principles never), and under a profile only
        // where its outward tier allows it without asking (IMPROVEMENTS #74): a look-only or inside-only crew has none.
        val webOpen = profile?.serverWeb(ai.prefs, judgedOn) ?: ToolTiers.serverWeb(ai.prefs, judgedOn)
        val serverWeb = CliWeb.inHands(connection.provider, names, webOpen)
        // The provider's own web never passes through the app (the red team of O.4d): a task that has it is tainted from its start.
        if (serverWeb || CliWeb.byItself(connection.model)) reviews.taint(conversation, w.task, listOf(Taint.PROVIDER_WEB))
        // Going round in circles ends the run, said as a tool's answer: a throw is caught by the loop as a tool's failure,
        // and becomes an error over MCP (O.1's review: the old throw could never end anything).
        var circled = false

        suspend fun answer(call: Part.ToolUse): Part.ToolResult {
            val name = call.name.removePrefix("mcp__neue__")
            if (circled) return Part.ToolResult(call.id, call.name, ENDED, isError = true)
            // The crew's budget is spent (O.2): no more tools, the report now. The engine refuses the tool besides, and cuts
            // the task off after its next call whatever it does.
            w.limited?.let { return Part.ToolResult(call.id, call.name, "$it $REPORT_NOW", isError = true) }
            if (w.called(name + call.input)) {
                circled = true
                return Part.ToolResult(call.id, call.name, CIRCLING, isError = true)
            }
            w.progress(name.replace('_', ' ').replaceFirstChar(Char::titlecase))
            beforeTool?.invoke(conversation, w.task, call)
            // The study's browser is one thing, driven by one task at a time (O.2c, D): a second waits its turn.
            if (drivesBrowser(name)) claims.take(Claims.BROWSER, claimant(conversation, w.task))
            val r = if (name !in names) {
                Part.ToolResult(call.id, call.name, "$name is not one of a ${w.role.name}'s tools here.", isError = true)
            } else {
                // The host answers on the main thread, as it does for the panel and a study: the state is Compose's.
                w.tool { withContext(Dispatchers.Main + crewRun) { ai.host.run(call) } }
            }
            val footer = CrewView.footer(w.unread())
            return if (footer.isEmpty()) r else r.copy(content = r.content + footer)
        }

        val served = if (runsAsCli(connection)) {
            ai.ownMcp(offered) { call -> answer(call) } ?: error("The app could not open the tools to the command-line app.")
        } else {
            null
        }
        val model = try {
            // What its run's connection, and its own, may do now holds for its provider's web too, as it does for its tools.
            // One that holds its web already is ended for it only by what was tightened, on the connections it began on: never by
            // the panel's going over to another.
            val began = listOfNotNull(judgedOn, ai.runConnection ?: ai.prefs.connection)
            fun open(of: List<AiConnection>): Boolean = ai.prefs.let { p -> of.all { ToolTiers.serverWeb(p, it.heldNow(p)) } }
            HeldBackend(
                ai.agentBackends?.invoke(connection)?.let { ai.heldToSettings(connection, it) } ?: ai.newBackend(connection, served),
                web = { open(listOfNotNull(judgedOn, ai.runConnection ?: ai.prefs.connection)) },
                webEnds = { open(began) },
            )
        } catch (t: Throwable) {
            served?.stop()
            throw t
        }
        // Its conversation: taken up from its transcript when resumed, a call cut off mid-way answered as interrupted.
        val transcript = transcriptOf(conversation, w.task)
        val mine = era
        val start = if (resumed) {
            interrupted(withContext(files) { readTranscript(transcript) } ?: error("Its transcript could not be read."))
        } else {
            // Its brief is the agent that started it speaking, never the person (REDTEAM X2): never evidence of a number.
            listOf(ChatTurn.user(w.brief).copy(by = "agent:${w.parent}"))
        }
        val turns = start.toMutableList()
        heard.addAll(start)
        keep(w, transcript, turns, mine, durable = true)
        try {
            // Its last words were written, and the app ended before its log said so (B466): they are its report. Sent back to the
            // model they would be a conversation that ends in its own words, which a provider refuses. A turn a provider had only
            // paused (its own web search, cut off in that moment) is not told apart: its half answer is taken too.
            start.last().takeIf { resumed && it.role == Role.ASSISTANT && it.toolUses.isEmpty() }?.let { last ->
                return CrewEngine.Outcome(Assumptions.appended(last.text, turns).trim(), if (last.text.isBlank()) "It ended without a report." else null)
            }
            var report = ""
            var failed: String? = null
            var cut = false
            // The model the provider said answered (2026-12): on each round's spend and on the task's end.
            var answeredBy = ""
            withContext(crewRun) {
                AgentLoop(
                    model,
                    ToolRunner { answer(it) },
                    maxSteps = w.steps,
                    now = System::currentTimeMillis,
                    budget = ai.budgetFor(connection),
                    // Reading tools of one round at once (O.1): an agent's reading changes nothing, so order is no matter.
                    together = { call -> AiTools.named(call.name)?.let { ToolTiers.tiersOf(it, call.input) == setOf(ToolTier.READ) } == true },
                ).run(
                    // A plan's command-line app runs its own loop: its turns are held to the agent's steps there.
                    TurnRequest(system, start, offered, connection.model, effort ?: w.role.effort, serverWeb = serverWeb, maxTurns = w.steps),
                ).tracedFor(ai, "agent:${w.role.name}", conversation, connection).collect { e ->
                    // The transcript, kept after every turn (O.2b): what a resume takes up.
                    if (e is AgentEvent.Appended) {
                        turns += e.turn
                        heard += e.turn
                        // Write-ahead (the review of 81dc8074, 3): a turn that asks for calls is on disk before they run —
                        // the loop's emit waits for this collector — so a resume never decides a call again it already made.
                        keep(w, transcript, turns, mine, durable = e.turn.role == Role.ASSISTANT && e.turn.toolUses.isNotEmpty())
                    }
                    when (e) {
                        is AgentEvent.ToolSeen -> reviews.providerRan(conversation, w.task, e.name, e.summary)
                        is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) {
                            report = e.turn.text
                            w.draft(report)
                        }
                        is AgentEvent.Round -> {
                            if (e.served.isNotBlank()) answeredBy = e.served
                            w.spent(priced(e.usage, connection), e.served)
                        }
                        // The backend's typed reason kept in front of its words: a campaign's failover reads it (CrewFailure).
                        is AgentEvent.Failed -> failed = CrewFailure.word(e.message, e.auth, e.retryable)
                        is AgentEvent.Done -> {
                            cut = e.outOfSteps
                            if (e.served.isNotBlank()) answeredBy = e.served
                        }
                        else -> Unit
                    }
                }
            }
            return (when {
                failed != null -> CrewEngine.Outcome(report, failed)
                circled -> CrewEngine.Outcome(report, "Went round in circles: the same tool with the same input three times running.")
                // What it went on without, counted by the app (Overnight): never left to the model to mention.
                cut -> CrewEngine.Outcome(Assumptions.appended("${PromptBuilder.HELPER_CUT_SHORT}\n\n${report.ifBlank { "(Nothing written yet.)" }}", turns))
                report.isBlank() -> CrewEngine.Outcome(Assumptions.appended("", turns).trim(), "It ended without a report.")
                else -> CrewEngine.Outcome(Assumptions.appended(report, turns))
            }).copy(served = answeredBy)
        } finally {
            withContext(NonCancellable) { claims.releaseAll(claimant(conversation, w.task)) }
            closeBackend(model)
            served?.stop()
        }
    }

    private val full = HashSet<String>()

    /** A test's look at the moment a tool is about to run (what is on disk then); never set in the app. */
    internal var beforeTool: (suspend (conversation: String, task: String, call: Part.ToolUse) -> Unit)? = null

    /**
     * Its transcript written after each turn, on one thread so turns land in order; past [TRANSCRIPT_CAP] it is written no
     * more and the task is said to be no longer resumable (the review of O.2b's plan: never truncated).
     */
    private suspend fun keep(w: CrewEngine.Work, file: File, turns: List<ChatTurn>, mine: Int, durable: Boolean = false) {
        if (era != mine || synchronized(full) { file.path in full }) return
        val text = TRANSCRIPT_JSON.encodeToString(ListSerializer(ChatTurn.serializer()), turns)
        if (text.length > TRANSCRIPT_CAP) {
            synchronized(full) { full += file.path }
            w.transcriptFull()
            writer.launch { file.delete() }
            return
        }
        if (durable) withContext(files) { if (era == mine) whole(file, text) } else writer.launch { if (era == mine) whole(file, text) }
    }

    /**
     * Written whole or not at all, through the one helper the app's files use (`AiFiles.write`: a file beside it, moved
     * over it in one step, falling back where a filesystem has no atomic move), so a kill never leaves it torn.
     */
    private fun whole(file: File, text: String) = ai.files.write(file.relativeTo(ai.files.root).path.replace(File.separatorChar, '/'), text)

    private fun readTranscript(file: File): List<ChatTurn>? =
        runCatching { TRANSCRIPT_JSON.decodeFromString(ListSerializer(ChatTurn.serializer()), file.readText()) }.getOrNull()?.takeIf { it.isNotEmpty() }

    companion object {
        /** How long after it began a crew the app closed under is still taken up at launch (REDTEAM R2). */
        const val REOPEN_WINDOW_MS = 24 * 3_600_000L

        /** How long a question in the tray waits under a profile before it is taken as no (REDTEAM R5). */
        const val TRAY_DEADLINE_MS = 30 * 60_000L

        /** The holders that are the app's own jobs, not a crew's tasks. */
        val JOB_HOLDERS = listOf("sleep/", "study/", "exam/")

        /** A task's transcript file in its folder (O.2b). */
        const val TRANSCRIPT = "session.json"

        /** How long a crew's log waits at most for its conversation to be on the disk. */
        const val SAVES_MS = 5_000L

        /** Past this many characters a transcript is no longer kept, and its task no longer resumable. */
        const val TRANSCRIPT_CAP = 2_000_000

        private val TRANSCRIPT_JSON = Json { ignoreUnknownKeys = true; encodeDefaults = false }

        /** What a call cut off by the app closing is answered with on resume (the review of O.2b's plan, B). */
        const val INTERRUPTED = "This call was interrupted when the app closed; whether it took effect is unknown. Check before repeating it."

        /**
         * A transcript as the app left it, made whole: every call already answered stays answered and is never run again; a
         * call with no answer — cut off mid-way — is answered as interrupted, and only then does the model go on.
         */
        fun interrupted(turns: List<ChatTurn>): List<ChatTurn> {
            val last = turns.lastOrNull() ?: return turns
            if (last.role != Role.ASSISTANT || last.toolUses.isEmpty()) return turns
            return turns + ChatTurn(Role.USER, last.toolUses.map { Part.ToolResult(it.id, it.name, INTERRUPTED, isError = true) })
        }

        /**
         * A call's use with its price at list prices where the provider gave none (a plan's app gives its own), so a dollar
         * budget can count it; a model the table does not hold stays unpriced, and a dollar budget then stops (fails closed).
         */
        fun priced(u: Usage, connection: AiConnection): Usage =
            if (u.costUsd != null) u else Prices.of(connection)?.let { u.copy(costUsd = Prices.cost(it, u)) } ?: u

        const val BUDGET_ACTION = "crew_budget"

        const val REPORT_NOW = "Write your report now, in a few lines, with what you found: no more tools."

        private const val CLI = "cli:"

        /** The app's own checks: one at a time on this desk, whatever the connection. */
        const val CHECKS = "checks:local"

        /** Shootout's requests' lane (O.5b): at once as an API connection allows, apart from checks and sleeps. */
        const val SHOOTOUT = "shootout:local"

        /** O.5c: a match's seats, one cue at a time in their match's crew. */
        const val MATCHES = "matches:local"

        /** A course study's lane (h2b): one at a time on this desk. */
        const val STUDIES = "studies:local"

        /** The crew a course study runs in (h2b): one a course. */
        fun studyCrew(course: String) = "study-$course"

        /** A sleep's lane (O.5a): one at a time, apart from the checks. */
        const val SLEEPS = "sleeps:local"
        private const val API = "api:"

        /** How long `delegate` waits for its scout before stopping it. */
        const val DELEGATE_WAIT = 30 * 60_000L

        const val CIRCLING = "You have called this tool with this input three times running: your run ends here. Write your report now, with what you found."
        const val ENDED = "Your run has ended: write your report now, with no more tools."

    }
}
