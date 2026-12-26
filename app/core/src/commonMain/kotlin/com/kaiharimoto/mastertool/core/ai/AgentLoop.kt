package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.wire.ProviderTrouble
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow

/** What one call to a model is asked. */
data class TurnRequest(
    /** The instructions, frozen for the session (persona, memory snapshot, tool map, skills index). */
    val system: String,
    /** Every turn so far, the new user turn last. */
    val history: List<ChatTurn>,
    val tools: List<ToolSpec>,
    /** The model's id, as the provider names it; empty for the provider's default. */
    val model: String = "",
    /** "low", "medium", "high"… where the provider has effort; empty for its default. */
    val effort: String = "",
    /**
     * The provider's own session to carry on (a CLI's session id), when it keeps the
     * history itself; null starts one.
     */
    val resume: String? = null,
    /**
     * Whether the provider may run [tools]' `web_search`/`web_fetch` on its own side — Anthropic's server tools, a CLI's own
     * WebSearch/WebFetch, Codex's live search — where the app never sees the call (the red team, 2026-10). True only when the
     * person allows reaching outside the app without asking (`ToolTiers.serverWeb`); otherwise the app's own web tools are
     * sent as ordinary tools, so every call passes `AiHost` and is asked about or refused. False unless a caller says.
     */
    val serverWeb: Boolean = false,
    /**
     * The most turns a command-line app may take inside its own loop (Phase O, O.1's review: a crew's agent on a plan ran
     * with no limit, the app's step cap applying only to loops it runs itself). Null: the app's own default for it.
     */
    val maxTurns: Int? = null,
    /**
     * O.3b: Anthropic's advisor model to offer as its server tool (`Advisor`), or null for none — the same on every request
     * of a conversation once sent (set once). Only the Anthropic wire reads it.
     */
    val advisor: String? = null,
    /**
     * Messages the person queued while this run works (2026-12), taken as they are read: a backend that runs its own loop
     * and can take words mid-run ([ModelBackend.takesQueueMidRun], Claude Code over stream-json) reads them itself. Null:
     * nothing is taken mid-run.
     */
    val inbox: (() -> List<Queued>)? = null,
)

/** What a backend reports while it answers. */
sealed interface BackendEvent {
    /** Words as they arrive. */
    data class TextDelta(val text: String) : BackendEvent

    /** The model's thinking as it arrives, where the provider shows it: for the chat, not the answer. */
    data class ReasoningDelta(val text: String) : BackendEvent

    /**
     * A tool the provider ran itself (a CLI's web search), or one of ours it called
     * through the app's MCP server — shown as a line in the chat, never run again here.
     */
    data class ToolSeen(val name: String, val summary: String) : BackendEvent

    /** A line of progress that is not the answer ("Reconnecting…"). */
    data class Status(val text: String) : BackendEvent

    /** The provider's session, when it keeps one (a CLI). */
    data class Session(val id: String) : BackendEvent

    /** The provider, about to be said to have failed, asks for this many seconds before it is asked again. */
    data class AsksToWait(val seconds: Long) : BackendEvent

    /**
     * The answer is complete. [turn] is the assistant's turn to append — with its tool
     * calls when [stop] is [StopReason.TOOL_USE] — or null when the provider kept the
     * turn itself (a CLI) and only [text] is known. [served]: the model the provider says answered (Anthropic's
     * `message.model`, an OpenAI-compatible chunk's `model`, Claude Code's `init`), never the setting; empty when unsaid.
     */
    data class Finished(
        val stop: StopReason,
        val turn: ChatTurn?,
        val usage: Usage? = null,
        val text: String = "",
        val served: String = "",
    ) : BackendEvent

    /** Words the person queued, taken in by a backend that runs its own loop at its next step: [turn] is the person's. */
    data class Delivered(val turn: ChatTurn) : BackendEvent

    /**
     * An app with a loop of its own has begun on what it was sent so far, the queued words too, but for the last [left] it was
     * handed: it is never sent again (B470).
     */
    data class Taken(val left: Int = 0) : BackendEvent

    /** What a run that then [Failed] had used, where it says: spent all the same (B468). */
    data class Spent(val usage: Usage) : BackendEvent

    /**
     * What then [Failed] had begun on an answer, its thinking or a call among it: it is paid for, and never asked again by
     * itself. [usage]: what the provider told of its cost, the [whole] of it or only so far.
     */
    data class Lost(val usage: Usage?, val whole: Boolean) : BackendEvent

    /** It could not answer. [auth]: the login or key is the problem, which the wizard can fix. */
    data class Failed(val message: String, val auth: Boolean = false, val retryable: Boolean = false) : BackendEvent

    /** What the provider told that this cost. */
    val paid: Usage? get() = when (this) {
        is Finished -> usage
        is Spent -> usage
        is Lost -> usage
        else -> null
    }
}

/**
 * A way to reach a model: an API the app talks to itself, or a CLI that runs its
 * own loop. The app's tools are the same either way — sent as functions to an API,
 * served over MCP to a CLI.
 */
interface ModelBackend {
    /**
     * True for a CLI: it calls the tools itself (through the app's MCP server) and
     * answers with the finished turn, so [AgentLoop] does not run tools for it.
     */
    val runsOwnLoop: Boolean

    /**
     * Whether words the person queued reach the model before the run ends (2026-12): an API does, with the next tool
     * results; a command-line app only where it reads stdin mid-run (Claude Code, proven). Else they go as the next message.
     */
    val takesQueueMidRun: Boolean get() = !runsOwnLoop

    fun turn(request: TurnRequest): Flow<BackendEvent>
}

/** Runs one of the app's tools. Suspends while the person is asked to confirm. */
fun interface ToolRunner {
    suspend fun run(call: Part.ToolUse): Part.ToolResult
}

/** What the chat hears while Ai answers. */
sealed interface AgentEvent {
    data class Text(val delta: String) : AgentEvent
    data class Reasoning(val delta: String) : AgentEvent
    data class Status(val text: String) : AgentEvent

    /** Something the person should still read once the answer is done: a limit reached, history shortened. */
    data class Notice(val text: String) : AgentEvent
    data class Session(val id: String) : AgentEvent

    /** What the person said so far has been taken up, but for their last [left] messages: `CliCarry.taken` marks it. */
    data class Taken(val left: Int = 0) : AgentEvent

    /** A turn is final and belongs in the history (Ai's, or the tool results answering it). */
    data class Appended(val turn: ChatTurn) : AgentEvent

    /** The round is asked again after a stumble (1.0.98): what it thought on the failed try is dropped, not doubled. */
    data object Retrying : AgentEvent

    /** A tool is being run. */
    data class ToolRunning(val call: Part.ToolUse) : AgentEvent

    /**
     * A tool has run, and this is what it said (1.0.98): told as each lands, so a Stop between two calls of one round
     * keeps the real results of those that ran — never "not run" for a call whose effects happened.
     */
    data class ToolDone(val result: Part.ToolResult) : AgentEvent

    /** A tool the CLI ran or called: its line in the chat. */
    data class ToolSeen(val name: String, val summary: String) : AgentEvent

    /**
     * One call to the model is done, and what it read and wrote (1.0.56). [measured] is false when
     * the backend runs its own loop and the numbers are the whole run's, not one call's.
     */
    data class Round(val usage: Usage, val measured: Boolean, val served: String = "") : AgentEvent

    /**
     * The run is over. [outOfSteps]: it was stopped at its cap of rounds, not finished, so its last words are not its answer.
     * [served]: the model the provider last said answered; empty when it never said.
     */
    data class Done(val stop: StopReason, val usage: Usage, val outOfSteps: Boolean = false, val served: String = "") : AgentEvent
    /** [retryable]: the provider said it was busy or unreachable — worth trying again later (unattended work waits it out). */
    data class Failed(val message: String, val auth: Boolean, val retryable: Boolean = false) : AgentEvent
}

/**
 * The loop every agent harness is: ask the model; if it asked for tools, run them,
 * hand back every result in one turn, and ask again; stop when it answers without
 * one, or after [maxSteps] rounds. A CLI backend runs this loop inside itself, so
 * for it this is a single round.
 */
class AgentLoop(
    private val backend: ModelBackend,
    private val tools: ToolRunner,
    private val maxSteps: Int = MAX_STEPS,
    private val now: () -> Long = { 0L },
    /** Waits before trying a failed call again that the provider says may work (1.0.47). */
    private val retryDelays: List<Long> = listOf(1_000, 4_000),
    /** The model's window in tokens: past most of it, old tool results are shortened. 0: never. */
    private val budget: Int = 0,
    /**
     * Calls of one round that may run at the same time as the calls beside them (Phase O, O.1): a crew's agent's reading
     * tools. None by default — the panel's tools change the one deck on screen, in the order the model wrote them.
     */
    private val together: (Part.ToolUse) -> Boolean = { false },
    /**
     * What the person queued while the run works (2026-12), taken as read: on an API, with the next tool results, led by
     * [QueuedWords.LEAD]; a backend that runs its own loop is handed it on the request. What is queued during the last
     * round is left here, for the caller to send as the next message once the answer lands. Null — every loop but the
     * panel's own run — takes nothing, and a command-line app is launched exactly as before.
     */
    private val inbox: (() -> List<Queued>)? = null,
    /** Any one tool result's characters before it joins the history ([Compaction.RESULT_CAP]); the harness lab's arms may set it. */
    private val resultCap: Int = Compaction.RESULT_CAP,
    /** The share of [budget] past which old tool results are shortened, how many newest turns stay whole, and what an old result is cut to. */
    private val pruneAt: Double = PRUNE_AT,
    private val pruneKeep: Int = PRUNE_KEEP,
    private val pruneTo: Int = Compaction.PRUNED,
    /**
     * The history edited before each round, or null: the harness lab's alone (`docs/harness/LAB.md`; a written chapter kept as a
     * line once its words are on disk). Every shipped loop leaves it null, so its history is exactly what was said.
     */
    private val shorten: ((List<ChatTurn>) -> List<ChatTurn>)? = null,
) {
    fun run(request: TurnRequest): Flow<AgentEvent> = flow {
        var history = request.history
        var usage = Usage()
        var served = ""
        val handed = if (backend.runsOwnLoop && backend.takesQueueMidRun) inbox else null
        var resume = request.resume
        var pruned = false
        for (step in 0 until maxSteps) {
            // A long run of tools grows the history fast; old results are the first to go (1.0.47).
            shorten?.let { history = it(history) }
            if (budget > 0 && !backend.runsOwnLoop && Compaction.estimate(request.system, history, request.tools) > budget * pruneAt) {
                val shorter = Compaction.prune(history, keep = pruneKeep, max = pruneTo)
                if (shorter != history) {
                    history = shorter
                    if (!pruned) emit(AgentEvent.Notice("Old tool results were shortened to fit the model's memory."))
                    pruned = true
                }
            }
            var finished: BackendEvent.Finished? = null
            var failed: BackendEvent.Failed? = null
            var attempt = 0
            var overflowRetried = false
            while (true) {
                finished = null
                failed = null
                var said = false
                var wait: Long? = null
                var lost: BackendEvent.Lost? = null
                backend.turn(request.copy(history = history, resume = resume, inbox = handed)).collect { event ->
                    when (event) {
                        is BackendEvent.TextDelta -> {
                            said = true
                            emit(AgentEvent.Text(event.text))
                        }
                        is BackendEvent.ReasoningDelta -> emit(AgentEvent.Reasoning(event.text))
                        is BackendEvent.Status -> emit(AgentEvent.Status(event.text))
                        is BackendEvent.ToolSeen -> emit(AgentEvent.ToolSeen(event.name, event.summary))
                        is BackendEvent.Session -> {
                            resume = event.id
                            emit(AgentEvent.Session(event.id))
                        }
                        is BackendEvent.AsksToWait -> wait = event.seconds
                        is BackendEvent.Finished -> finished = event
                        is BackendEvent.Failed -> failed = event
                        is BackendEvent.Taken -> emit(AgentEvent.Taken(event.left))
                        is BackendEvent.Spent, is BackendEvent.Lost -> {
                            if (event is BackendEvent.Lost) lost = event
                            event.paid?.let {
                                usage += it
                                emit(AgentEvent.Round(it, measured = !backend.runsOwnLoop, served = ""))
                            }
                        }
                        is BackendEvent.Delivered -> {
                            history = history + event.turn
                            emit(AgentEvent.Appended(event.turn))
                        }
                    }
                }
                val f = failed ?: break
                // Too long: the history, shortened hard, once — and only if it really got shorter.
                if (!overflowRetried && !said && lost == null && !backend.runsOwnLoop && Compaction.overflowed(f.message)) {
                    val shorter = Compaction.prune(history, keep = 2, max = 300)
                    overflowRetried = true
                    if (shorter != history) {
                        history = shorter
                        emit(AgentEvent.Notice("The conversation was too long for the model; old tool results were shortened."))
                        continue
                    }
                }
                // A busy or broken moment on the provider's side: try again, but never after words went out, nor after thinking
                // or a call that is paid for.
                // An app with a loop of its own has run its tools already: asked again, it would run them again.
                // One that says for how long is waited for (B1175), unless that is too long to be left waiting without a word.
                val asks = wait ?: 0
                if (f.retryable && !said && lost == null && !backend.runsOwnLoop && attempt < retryDelays.size && asks <= ProviderTrouble.PATIENCE) {
                    val pause = maxOf(retryDelays[attempt], asks * 1_000)
                    emit(AgentEvent.Retrying)
                    emit(AgentEvent.Status(if (pause == retryDelays[attempt]) "The provider stumbled; trying again…" else "The provider asks to wait $asks seconds; then it is asked again…"))
                    delay(pause)
                    attempt++
                    continue
                }
                // What a person can do about it: a wait the provider named, or a conversation it cannot read.
                failed = f.copy(message = listOfNotNull(
                    f.message,
                    when {
                        f.retryable && asks > ProviderTrouble.PATIENCE -> ProviderTrouble.asks(asks)
                        !backend.runsOwnLoop && Compaction.overflowed(f.message) -> ProviderTrouble.TOO_LONG
                        else -> null
                    },
                    lost?.takeUnless { it.whole }?.let { if (it.usage == null) ProviderTrouble.UNCOUNTED else ProviderTrouble.COUNTED_IN_PART },
                ).reduce { said, more -> said.trimEnd().removeSuffix(".") + ". " + more })
                break
            }
            failed?.let {
                emit(AgentEvent.Failed(it.message, it.auth, it.retryable))
                return@flow
            }
            val done = finished ?: run {
                emit(AgentEvent.Failed("The model stopped without an answer.", auth = false))
                return@flow
            }
            if (done.served.isNotBlank()) served = done.served
            done.usage?.let {
                usage += it
                emit(AgentEvent.Round(it, measured = !backend.runsOwnLoop, served = done.served))
            }
            // What no document could hold is kept as text, and its call is told so and not run (B1097).
            val (turn, refused) = (done.turn ?: done.text.takeIf { it.isNotBlank() }?.let { ChatTurn.assistant(it, now()) })?.let(KeptNumbers::kept) ?: (null to emptyMap())
            if (turn != null) {
                history = history + turn
                emit(AgentEvent.Appended(turn))
            }
            // Paused mid-way through the provider's own tools: sent back as it is, it carries on (1.0.47).
            if (done.stop == StopReason.PAUSED && !backend.runsOwnLoop) continue
            val calls = turn?.toolUses.orEmpty()
            // Cut off, at the model's length limit or by the connection (1.0.98, the red team): said, so a cut answer never passes for a whole one.
            if (done.stop == StopReason.MAX_TOKENS && !backend.runsOwnLoop) {
                emit(AgentEvent.Notice(if (calls.isEmpty()) CUT_ANSWER else CUT_CALLS))
            }
            // An app with a loop of its own came to the turns it was given (B467): out of steps, as this loop's own end is.
            if (backend.runsOwnLoop && done.stop == StopReason.MAX_TOKENS) {
                emit(AgentEvent.Notice("Stopped after ${request.maxTurns ?: maxSteps} rounds of tools. Say “go on” to continue."))
                emit(AgentEvent.Done(done.stop, usage, outOfSteps = true, served = served))
                return@flow
            }
            // Nothing at all, to the person's own words: said, or the question seems never to have been heard (B1172).
            if (step == 0 && !backend.runsOwnLoop && done.stop == StopReason.END && calls.isEmpty() && turn?.text.isNullOrBlank()) {
                emit(AgentEvent.Notice(ProviderTrouble.NOTHING))
            }
            if (backend.runsOwnLoop || done.stop != StopReason.TOOL_USE || calls.isEmpty()) {
                emit(AgentEvent.Done(done.stop, usage, served = served))
                return@flow
            }
            // One after another, on purpose: tools change the one deck on screen, and the order the model wrote them in is
            // the order it meant. Only calls the caller says may run [together] do, a few at a time, each run of them
            // between the others in its place (O.1); their results go back in the order they were asked.
            val results = ArrayList<Part.ToolResult>(calls.size)
            for (batch in batches(calls, refused.keys)) {
                batch.forEach { emit(AgentEvent.ToolRunning(it)) }
                val done = if (batch.size == 1) listOf(refused[batch[0].id]?.let { Part.ToolResult(batch[0].id, batch[0].name, it, isError = true) } ?: runOne(batch[0])) else coroutineScope { batch.map { async { runOne(it) } }.awaitAll() }
                done.forEach { emit(AgentEvent.ToolDone(it)); results += it }
            }
            // Every result in one turn: splitting them teaches a model to stop calling tools together. Pictures a
            // result brings (1.1.x) follow the results in that turn, where every wire may put a picture. Words the person
            // queued while the tools ran (2026-12) ride on the last result, read by the model at this step.
            val answer = ChatTurn(Role.USER, QueuedWords.onResults(results, inbox?.invoke().orEmpty()) + results.flatMap { it.pictures }, now())
            history = history + answer
            emit(AgentEvent.Appended(answer))
        }
        emit(AgentEvent.Notice("Stopped after $maxSteps rounds of tools. Say “go on” to continue."))
        emit(AgentEvent.Done(StopReason.MAX_TOKENS, usage, outOfSteps = true, served = served))
    }

    /** One call, its result held to [Compaction.RESULT_CAP] and its failure said, never thrown. */
    private suspend fun runOne(call: Part.ToolUse): Part.ToolResult = try {
        // No one result may crowd out the conversation: head and tail kept (1.0.47).
        tools.run(call).let { r -> if (r.content.length > resultCap) r.copy(content = Compaction.cut(r.content, resultCap)) else r }
    } catch (c: CancellationException) {
        throw c
    } catch (t: Throwable) {
        Part.ToolResult(call.id, call.name, "The app failed running ${call.name}: ${t.message ?: t::class.simpleName}", isError = true)
    }

    /** [calls] in order, cut into runs: each call that must run alone on its own, neighbours that may run [together] at most [TOGETHER] a run. */
    private fun batches(calls: List<Part.ToolUse>, refused: Set<String>): List<List<Part.ToolUse>> {
        val together = { call: Part.ToolUse -> together(call) && call.id !in refused }
        val out = mutableListOf<MutableList<Part.ToolUse>>()
        for (call in calls) {
            val last = out.lastOrNull()
            if (together(call) && last != null && last.size < TOGETHER && together(last.last())) last += call else out += mutableListOf(call)
        }
        return out
    }

    companion object {
        const val MAX_STEPS = 24

        /** Past this share of the window old tool results are shortened, all but the newest [PRUNE_KEEP] turns (1.0.47). */
        const val PRUNE_AT = 0.8
        const val PRUNE_KEEP = 6

        /** The most calls of one round run at the same time. */
        const val TOGETHER = 4
        const val CUT_ANSWER = "The answer was cut off, at the model's length limit or by the connection: it is not complete. Say “go on” for the rest."
        const val CUT_CALLS = "The answer was cut off at the model's length limit while asking for tools: they were not run. Say “go on” to try again."

        private const val NOT_RUN = "Not run: the answer ended before it ran."
        private const val STOPPED = "Stopped by the person before it ran."
        private const val BY_STOP = "Interrupted while it ran, by the person's Stop"

        /** Whether [r] is what a call was told whose answer the model or the person ended: nothing broke off, and there is no rest. */
        fun endedThere(r: Part.ToolResult): Boolean = r.isError && (r.content == NOT_RUN || r.content == STOPPED || r.content.startsWith(BY_STOP))

        /** What a tool call that never got its result is told (1.0.98): why, and whether its effects may have happened. */
        fun unanswered(call: Part.ToolUse, ran: Part.ToolResult?, running: Boolean, stopped: Boolean): Part.ToolResult = when {
            ran != null -> ran
            running -> Part.ToolResult(
                call.id, call.name,
                "${if (stopped) BY_STOP else "Interrupted while it ran"}: some of its effect may have happened. Check the app's state before doing it again.",
                isError = true,
            )
            stopped -> Part.ToolResult(call.id, call.name, STOPPED, isError = true)
            else -> Part.ToolResult(call.id, call.name, NOT_RUN, isError = true)
        }
    }
}
