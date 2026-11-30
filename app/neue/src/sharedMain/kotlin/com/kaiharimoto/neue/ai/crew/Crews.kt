package com.kaiharimoto.neue.ai.crew

import androidx.compose.runtime.mutableStateMapOf
import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.crew.AgentRole
import com.kaiharimoto.mastertool.core.ai.crew.CrewBounds
import com.kaiharimoto.mastertool.core.ai.crew.CrewEngine
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewFold
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.CrewView
import com.kaiharimoto.mastertool.core.ai.crew.Roles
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
 * the panel's status, face or Chessy's copies — and the crew's tools know who is asking.
 */
class CrewRun(val crew: String, val task: String, val role: AgentRole) : AbstractCoroutineContextElement(Key) {
    /** How the person is told who asks: "t2, a scout". */
    val label: String get() = "$task, a ${role.name}"

    companion object Key : CoroutineContext.Key<CrewRun>
}

/**
 * Ai's crews (Phase O, O.1; `docs/phases/O.md`): one [CrewEngine] a conversation, its tasks each their own conversation on
 * their own backend — on a plan's command-line app, their own process with a tool server serving only their role's tools.
 * The engine is the supervisor's code (limits, lanes, the log); this builds each task's model and tools, and keeps the log
 * as `<data>/ai/crews/<conversation>/log.jsonl`. Runs are the desk's (kai, 2026-11-30).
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

    /** [conversation]'s crew, begun on first use. */
    fun of(conversation: String): CrewEngine = synchronized(engines) {
        engines.getOrPut(conversation) {
            val dir = File(File(ai.files.root, CrewLog.FOLDER), safe(conversation))
            val engine = CrewEngine(
                conversation,
                work,
                bounds,
                now = System::currentTimeMillis,
                persist = { e -> writer.launch { dir.mkdirs(); File(dir, CrewLog.FILE).appendText(CrewLog.line(e) + "\n") } },
                atOnce = { lane -> if (lane.startsWith(CLI)) bounds.atOnceCli else bounds.atOnceApi },
            )
            ai.scope.launch { engine.entries.collect { shown[conversation] = CrewFold.fold(it) } }
            engine
        }
    }

    /**
     * Starts [role] for [caller] (an agent of a crew, or the panel's conversation when null) with [brief]; the conversation's
     * own connection, the one its run began on, is the agents' too.
     */
    suspend fun spawn(caller: CrewRun?, conversation: String, role: AgentRole?, brief: String, steps: Int?): CrewEngine.Spawned {
        val connection = ai.runConnection ?: ai.prefs.connection ?: return CrewEngine.Spawned(refused = "No connection is set up.")
        val lane = (if (runsAsCli(connection)) CLI else API) + connection.id
        return of(conversation).spawn(caller?.task ?: CrewEntry.ROOT, caller?.role, role, brief, steps, lane) { w ->
            run(w, conversation, connection)
        }
    }

    /** A Confirm from an agent: one at a time, so two agents never write over each other's question. */
    suspend fun asking(question: suspend () -> Boolean): Boolean = asking.withLock { question() }

    /** Stops every agent of [conversation]'s crew: the person's Stop, or a new conversation. */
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
     * included, and counted with the crew.
     */
    suspend fun delegate(conversation: String, task: String, steps: Int): Result<String> = runCatching {
        val s = spawn(null, conversation, Roles.SCOUT, "The job: " + task.trim(), steps)
        val id = s.task ?: error(s.refused ?: "The helper could not start.")
        val v = of(conversation).wait(listOf(id), all = true, timeoutMs = 30 * 60_000L).single()
        when {
            v.state.name == "DONE" -> v.report.ifBlank { error("The helper came back without a report.") }
            v.report.isNotBlank() -> "${PromptBuilder.HELPER_CUT_SHORT}\n\n${v.report}"
            else -> error(v.why.ifBlank { "The helper did not finish." })
        }
    }

    /** One agent's work: its own backend, its role's tools as the person's tiers allow them, the loop, its report. */
    private suspend fun run(w: CrewEngine.Work, conversation: String, connection: AiConnection): CrewEngine.Outcome {
        val crewRun = CrewRun(conversation, w.task, w.role)
        val offered: List<ToolSpec> = ToolTiers.offered(ai.tools.filter { it.name in w.role.tools }, ai.prefs, connection)
        val names = offered.map { it.name }.toSet()
        val system = PromptBuilder.helper(ai.name, ai.files.soul(ai.name)) + "\n\n" + w.role.instructions

        suspend fun answer(call: Part.ToolUse): Part.ToolResult {
            val name = call.name.removePrefix("mcp__neue__")
            if (w.called(name + call.input)) throw Circling()
            w.progress(name.replace('_', ' ').replaceFirstChar { it.uppercase() })
            val r = if (name !in names) {
                Part.ToolResult(call.id, call.name, "$name is not one of a ${w.role.name}'s tools.", isError = true)
            } else {
                // The host answers on the main thread, as it does for the panel and a study: the state is Compose's.
                withContext(Dispatchers.Main + crewRun) { ai.host.run(call) }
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
                    TurnRequest(system, listOf(ChatTurn.user(w.brief)), offered, connection.model, w.role.effort, serverWeb = ToolTiers.serverWeb(ai.prefs, connection)),
                ).tracedFor(ai, "agent:${w.role.name}", conversation, connection).collect { e ->
                    when (e) {
                        is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) report = e.turn.text
                        is AgentEvent.Round -> w.spent(e.usage)
                        is AgentEvent.Failed -> failed = e.message
                        is AgentEvent.Done -> cut = e.outOfSteps
                        else -> Unit
                    }
                }
            }
            failed?.let { return CrewEngine.Outcome(report, it) }
            return CrewEngine.Outcome(
                if (cut) "${PromptBuilder.HELPER_CUT_SHORT}\n\n${report.ifBlank { "(Nothing written yet.)" }}" else report.ifBlank { "(It ended without a report.)" },
            )
        } catch (c: Circling) {
            return CrewEngine.Outcome("", "Went round in circles: the same tool with the same input three times running.")
        } finally {
            closeBackend(model)
            served?.stop()
        }
    }

    private class Circling : Exception()

    companion object {
        private const val CLI = "cli:"
        private const val API = "api:"

        private fun safe(id: String): String = id.map { if (it.isLetterOrDigit() || it == '-' || it == '_') it else '_' }.joinToString("").take(80).ifBlank { "crew" }
    }
}
