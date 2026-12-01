package com.kaiharimoto.neue.ai.crew

import androidx.compose.runtime.mutableStateMapOf
import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.AgentRole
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
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.AiDesk
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.budgetFor
import com.kaiharimoto.neue.ai.closeBackend
import com.kaiharimoto.neue.ai.newBackend
import com.kaiharimoto.neue.ai.ownMcp
import com.kaiharimoto.neue.ai.runsAsCli
import com.kaiharimoto.neue.ai.tracedFor
import java.io.File
import kotlin.coroutines.AbstractCoroutineContextElement
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * One agent of a crew at work, carried in its coroutine's context (as [com.kaiharimoto.neue.ai.course.StudyRun] is for a
 * study's step): the host answers its tool calls for it — its role's tools alone, under the person's tiers, never touching
 * the panel's status, face or Chessy's copies — and the crew's tools know who is asking. [mode] is the conversation's that
 * started the crew: its bars hold for its agents too (O.1's review: a scout of a first-principles run could reach the web).
 */
class CrewRun(val crew: String, val task: String, val role: AgentRole, val mode: String) : AbstractCoroutineContextElement(Key) {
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
    private val writer = Background.scope("Ai's crew logs", Dispatchers.IO.limitedParallelism(1))
    private val engines = HashMap<String, CrewEngine>()
    private val asking = Mutex()
    private val bounds = CrewBounds()

    /** Each conversation's crew as it stands, for the panel; written on the main thread as the log grows. */
    val shown = mutableStateMapOf<String, CrewSnapshot>()

    /** Agents run here: the desktop app. */
    val here: Boolean get() = AiDesk.canRunCli

    /** [conversation]'s crew, begun on first use: a log file of its own for this run of the app. */
    fun of(conversation: String): CrewEngine = synchronized(engines) { engines.getOrPut(conversation) { engine(conversation, null) } }

    /**
     * A crew the person started (O.2): [conversation]'s, under [profile] and its budget, held by the engine. It replaces
     * any crew the conversation had; the person's start dialog is the only caller.
     */
    fun begin(conversation: String, profile: RunProfile): CrewEngine {
        stop(conversation)
        // The crew it replaces stops its clock too, or it would run to its budget and stop in the old log.
        synchronized(engines) { engines[conversation] }?.close()
        val engine = engine(conversation, profile.sanitised())
        synchronized(engines) { engines[conversation] = engine }
        return engine
    }

    /** The profile [conversation]'s crew runs under, or null for the panel's own scouts (the person's tiers alone). */
    fun profileOf(conversation: String?): RunProfile? = conversation?.let { synchronized(engines) { profiles[it] } }

    private val profiles = HashMap<String, RunProfile>()

    /** [conversation]'s crew when the person started it under a profile, else null. */
    fun budgeted(conversation: String): CrewEngine? =
        synchronized(engines) { if (conversation in profiles) engines[conversation] else null }?.takeIf { !it.ended }

    /** The root's model call, counted against its crew's budget when it has one (O.2), before the root's next tool. */
    suspend fun rootSpent(conversation: String?, u: Usage, connection: AiConnection) {
        val engine = conversation?.let { budgeted(it) } ?: return
        engine.rootSpent(priced(u, connection))
    }

    /** The root's answer is done: the crew's run ends once no agent works. */
    fun rootDone(conversation: String?) {
        val engine = conversation?.let { budgeted(it) } ?: return
        work.launch { engine.rootDone() }
    }

    private fun engine(conversation: String, profile: RunProfile?): CrewEngine {
        val dir = File(File(ai.files.root, CrewLog.FOLDER), AiMemory.safeId(conversation))
        val file = File(dir, CrewLog.file(System.currentTimeMillis()))
        synchronized(engines) { if (profile != null) profiles[conversation] = profile else profiles.remove(conversation) }
        // The profile's depth and agents at once, within the engine's own bounds (O.2a's review, 6).
        val held = if (profile == null) bounds else bounds.copy(depth = minOf(bounds.depth, profile.depth))
        val engine = CrewEngine(
            conversation,
            work,
            held,
            now = System::currentTimeMillis,
            persist = { e -> writer.launch { dir.mkdirs(); file.appendText(CrewLog.line(e) + "\n") } },
            atOnce = { lane -> minOf(if (lane.startsWith(CLI)) bounds.atOnceCli else bounds.atOnceApi, profile?.parallel ?: Int.MAX_VALUE) },
            // No plan reader exists yet (PlanUsage): a plan budget cannot be started, and reads as spent if it were.
            budget = profile?.let { CrewBudget(it.budget, System.currentTimeMillis(), planAtStart = null) },
            planNow = { null },
            ask = { q ->
                asking {
                    withContext(Dispatchers.Main) { ai.ask(Confirm("Go on with the crew?", q + "\n\nWhat a run used is never refunded.", action = BUDGET_ACTION)) }
                }
            },
            profile = profile,
        )
        ai.scope.launch { engine.entries.collect { shown[conversation] = CrewFold.fold(it) } }
        return engine
    }

    /**
     * Starts [role] for [caller] (an agent of a crew, or the panel's conversation when null) with [brief]; the conversation's
     * own connection, the one its run began on, is the agents' too, and its mode's bars are theirs.
     */
    suspend fun spawn(caller: CrewRun?, conversation: String, role: AgentRole?, brief: String, steps: Int?): CrewEngine.Spawned {
        val connection = ai.runConnection ?: ai.prefs.connection ?: return CrewEngine.Spawned(refused = "No connection is set up.")
        val lane = (if (runsAsCli(connection)) CLI else API) + connection.id
        val mode = caller?.mode ?: ai.session?.mode ?: AiSession.MODE_CHAT
        return of(conversation).spawn(caller?.task ?: CrewEntry.ROOT, caller?.role, role, brief, steps, lane) { w ->
            run(w, conversation, connection, mode)
        }
    }

    /** A Confirm from an agent: one at a time, so two agents never write over each other's question. */
    suspend fun asking(question: suspend () -> Boolean): Boolean = asking.withLock { question() }

    /** Stops every agent of [conversation]'s crew: the person's Stop, a new conversation, another opened. */
    fun stop(conversation: String?) {
        val engine = conversation?.let { synchronized(engines) { engines[it] } } ?: return
        work.launch { engine.cancelAll() }
    }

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

    /** One agent's work: its own backend, its role's tools as the person's tiers and its crew's mode allow them, the loop, its report. */
    private suspend fun run(w: CrewEngine.Work, conversation: String, connection: AiConnection, mode: String): CrewEngine.Outcome {
        val crewRun = CrewRun(conversation, w.task, w.role, mode)
        val barred = AiTools.barredIn(mode)
        val profile = profileOf(conversation)
        // Under a profile (O.2) a tool is offered only where every tier it needs is not Off under it: the profile is stricter
        // than the person's settings, never looser (RunProfile.policy).
        val offered: List<ToolSpec> = ToolTiers.offered(ai.tools.filter { it.name in w.role.tools && it.name !in barred }, ai.prefs, connection)
            .filter { spec -> profile == null || ToolTiers.tiersOf(spec, null).none { t -> profile.policy(t, ai.prefs, connection) == TierPrefs.OFF } }
        val names = offered.map { it.name }.toSet()
        val system = PromptBuilder.helper(ai.name, ai.files.soul(ai.name)) + "\n\n" + w.role.instructions
        // The provider's own web only where the mode allows the web at all (first principles never).
        val serverWeb = ToolTiers.serverWeb(ai.prefs, connection) && "web_search" !in barred && "web_fetch" !in barred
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
            w.progress(name.replace('_', ' ').replaceFirstChar { it.uppercase() })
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
            ai.agentBackends?.invoke(connection) ?: ai.newBackend(connection, served)
        } catch (t: Throwable) {
            served?.stop()
            throw t
        }
        try {
            var report = ""
            var failed: String? = null
            var cut = false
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
                    TurnRequest(system, listOf(ChatTurn.user(w.brief)), offered, connection.model, w.role.effort, serverWeb = serverWeb, maxTurns = w.steps),
                ).tracedFor(ai, "agent:${w.role.name}", conversation, connection).collect { e ->
                    when (e) {
                        is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) {
                            report = e.turn.text
                            w.draft(report)
                        }
                        is AgentEvent.Round -> w.spent(priced(e.usage, connection))
                        is AgentEvent.Failed -> failed = e.message
                        is AgentEvent.Done -> cut = e.outOfSteps
                        else -> Unit
                    }
                }
            }
            return when {
                failed != null -> CrewEngine.Outcome(report, failed)
                circled -> CrewEngine.Outcome(report, "Went round in circles: the same tool with the same input three times running.")
                cut -> CrewEngine.Outcome("${PromptBuilder.HELPER_CUT_SHORT}\n\n${report.ifBlank { "(Nothing written yet.)" }}")
                report.isBlank() -> CrewEngine.Outcome("", "It ended without a report.")
                else -> CrewEngine.Outcome(report)
            }
        } finally {
            closeBackend(model)
            served?.stop()
        }
    }

    companion object {
        /**
         * A call's use with its price at list prices where the provider gave none (a plan's app gives its own), so a dollar
         * budget can count it; a model the table does not hold stays unpriced, and a dollar budget then stops (fails closed).
         */
        fun priced(u: Usage, connection: AiConnection): Usage =
            if (u.costUsd != null) u else Prices.of(connection.provider, connection.model)?.let { u.copy(costUsd = Prices.cost(it, u)) } ?: u

        const val BUDGET_ACTION = "crew_budget"

        const val REPORT_NOW = "Write your report now, in a few lines, with what you found: no more tools."

        private const val CLI = "cli:"
        private const val API = "api:"

        /** How long `delegate` waits for its scout before stopping it. */
        const val DELEGATE_WAIT = 30 * 60_000L

        const val CIRCLING = "You have called this tool with this input three times running: your run ends here. Write your report now, with what you found."
        const val ENDED = "Your run has ended: write your report now, with no more tools."

    }
}
