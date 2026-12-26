package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.cli.ClaudeCli
import com.kaiharimoto.mastertool.core.ai.cli.ClaudeStream
import com.kaiharimoto.mastertool.core.ai.cli.CliCarry
import com.kaiharimoto.mastertool.core.ai.cli.CliLaunch
import com.kaiharimoto.mastertool.core.ai.cli.CliUnread
import com.kaiharimoto.mastertool.core.ai.cli.CliWeb
import com.kaiharimoto.mastertool.core.ai.cli.CodexCli
import com.kaiharimoto.mastertool.core.ai.cli.CodexStream
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiWire
import com.kaiharimoto.mastertool.core.ai.Queued
import com.kaiharimoto.mastertool.core.ai.QueuedWords
import com.kaiharimoto.mastertool.core.ai.Usage
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.flow.channelFlow
import kotlinx.coroutines.channels.ProducerScope
import java.io.File

/**
 * A coding-plan CLI as Ai's model: Claude Code (`claude -p`) or Codex (`codex exec`),
 * installed and signed in by the person. The CLI runs its own agent loop and reaches
 * the app's tools over [mcp]; this reads its event stream into the chat's events and
 * hands back the finished answer. The CLI keeps the conversation itself, carried on
 * turn to turn by its session id ([TurnRequest.resume]), so each turn sends only the
 * new message.
 *
 * It runs in [workDir], `<data>/cli-run` ([CliRun], 1.0.99): a folder of its own outside
 * Ai's folder ([aiRoot]), never a project of the person's, holding only this turn's
 * instructions and MCP configuration while it runs. Until 1.0.98 it ran in `<data>/ai/run`,
 * beside the keys.
 */
class CliBackend(
    private val wire: Wire,
    private val program: String,
    private val workDir: File,
    private val aiRoot: File,
    private val mcp: McpHandle,
) : ModelBackend {
    override val runsOwnLoop = true

    /**
     * Claude Code reads a user message written to its stdin mid-run at its next step (2026-12, proven on 2.1.336 with
     * `--input-format stream-json`: the message joined the same turn after a tool's result). Codex's `exec` takes its
     * prompt once, so words queued for it go as the next message.
     */
    override val takesQueueMidRun: Boolean get() = wire == Wire.CLAUDE_CLI

    // A channel flow (2026-12): the queue's watcher says a message is the person's the moment it is written, from its own
    // coroutine, rather than waiting for the app's next line — which a long tool call may hold back for half an hour.
    override fun turn(request: TurnRequest): Flow<BackendEvent> = channelFlow {
        val last = request.history.lastOrNull { it.role == Role.USER && !it.isToolResults }
        fun said(turn: ChatTurn): String = turn.parts.mapNotNull {
            when (it) {
                is Part.Context -> OpenAiWire.contextBlock(it.text)
                is Part.Text -> it.text
                else -> null
            }
        }.joinToString("\n\n")
        val message = last?.let(::said).orEmpty()
        // A run stopped before the program took its message left it unheard (B470): it goes with this one, its pictures too.
        // Where the program has no conversation of this yet, everything said before goes along.
        val unheard = CliCarry.unheard(request.history)
        val images = (unheard + listOfNotNull(last)).flatMap { it.images }
        val words = if (request.resume.isNullOrBlank()) CliCarry.message(request.history, message) else (unheard.map(::said) + message).joinToString("\n\n")
        workDir.mkdirs()
        // The CLI's own web tools only where the app offered its own (a mode that closes the web closes the CLI's), and only
        // when the person allows the outside without asking: under Ask the app's own web tools on its MCP server ask first.
        val web = CliWeb.forTurn(request)
        // This turn's files: owner-only, named for this turn alone (a helper's turn may run beside it), gone when it ends.
        val made = mutableListOf<File>()
        fun launch(words: String, resume: String?): CliLaunch = when (wire) {
            Wire.CLAUDE_CLI -> {
                val system = CliRun.turnFile(workDir, "system", "md", request.system).also { made += it }
                // The token lives in memory for the app's lifetime; on disk only in this file, only while this turn runs.
                val config = CliRun.turnFile(workDir, "mcp", "json", ClaudeCli.mcpConfig(mcp.url, mcp.token)).also { made += it }
                ClaudeCli.launch(program, words, system.absolutePath, config.absolutePath, request.model, request.effort, resume, images, web, request.maxTurns, streamInput = request.inbox != null)
            }
            else -> {
                // Codex takes no system prompt from the command line: the first message of a
                // conversation carries the instructions, and the CLI's session keeps them.
                val prompt = if (resume.isNullOrBlank()) "<instructions>\n${request.system}\n</instructions>\n\n$words" else words
                // Pictures are files under Ai's folder; Codex reads them itself. Its token goes by its environment, never a file.
                val pictures = images.mapNotNull { PictureFiles.ofConversation(aiRoot, it.file) }.map { it.absolutePath }
                CodexCli.launch(program, prompt, workDir.absolutePath, mcp.url, mcp.token, request.model, request.effort, resume, pictures, web)
            }
        }
        try {
            val told = mutableListOf<List<Queued>>()
            var run = run(launch(words, request.resume), request.inbox, told)
            // A conversation begun in the old working folder (1.0.99), or on another computer, or stopped before the program had
            // written it down, is not found: its words go to a new session instead, before anything of this turn was shown.
            if (!request.resume.isNullOrBlank() && !run.spoke && run.lostSession) {
                made.forEach { it.delete() }
                // What was queued went to a program that is gone, and is already shown as delivered: it goes with the words.
                val words = (listOf(CliCarry.message(request.history, message)) + told.map { QueuedWords.line(it) }).joinToString("\n\n")
                run = run(launch(words, null), request.inbox, told)
            }
            val exit = run.exit
            // An end in an error spent what it spent (B468).
            run.used?.let { send(BackendEvent.Spent(it)) }
            send(
                run.finished ?: BackendEvent.Failed(
                    (exit?.errTail?.lines()?.lastOrNull { it.isNotBlank() } ?: "").ifBlank { "${File(program).name} stopped (exit ${exit?.code ?: "?"})." },
                    auth = exit?.errTail?.let { ClaudeStream.looksLikeAuth(it) } == true,
                ),
            )
        } finally {
            made.forEach { it.delete() }
        }
    }

    /** How one launch ended: its last word, its exit, and whether it showed any of an answer. */
    private class Run(val finished: BackendEvent?, val exit: ProcessLine.Exit?, val spoke: Boolean, val used: Usage?, private val named: Boolean?) {
        private val told = (finished as? BackendEvent.Failed)?.let { it.auth || it.retryable } == true

        /** Claude Code says so; Codex's words for it are not known, and one that ended before it named any had none, but where it says why (B471). */
        val lostSession: Boolean
            get() = if (named != null) !named && finished !is BackendEvent.Finished && !told else CliCarry.lostSession((finished as? BackendEvent.Failed)?.message) || CliCarry.lostSession(exit?.errTail)
    }

    private suspend fun ProducerScope<BackendEvent>.run(launch: CliLaunch, inbox: (() -> List<Queued>)?, carried: MutableList<List<Queued>>): Run {
        val claude = ClaudeStream()
        val codex = CodexStream()
        var exit: ProcessLine.Exit? = null
        var spoke = false
        var named = false
        // The person's queued words (2026-12): looked for while Claude Code works, written to its stdin as a user message
        // and said to be theirs at once (`Delivered`). Closed at its `result`: a message written in that very moment is a
        // turn of its own, whose `result` is read too. What is taken and cannot be written (stdin already closed) is not
        // said: the panel gives back whatever it handed out and never saw delivered (`AiState.inFlight`).
        // Looked for only once the model answers: an app that ends before, its sign-in gone, never read it.
        val began = CompletableDeferred<Unit>()
        // What it was sent and has not begun on yet (B470). What is counted and what is said of it go together: words said to be
        // delivered and not yet counted would be taken for read.
        val unread = CliUnread()
        val told = Mutex()
        fun clock() = System.nanoTime() / 1_000_000
        val feed = if (inbox != null && wire == Wire.CLAUDE_CLI) Channel<String>(Channel.UNLIMITED) else null
        coroutineScope {
            val watcher = if (feed == null || inbox == null) null else launch {
                began.await()
                // not ambient: off the frame thread: a Claude Code run's queued messages, sent only when one waits
                while (isActive && !feed.isClosedForSend) {
                    val taken = inbox()
                    if (taken.isNotEmpty()) told.withLock {
                        val at = clock()
                        if (feed.trySend(ClaudeCli.userLine(QueuedWords.line(taken), emptyList())).isSuccess) {
                            carried += taken
                            send(BackendEvent.Delivered(QueuedWords.turn(taken, System.currentTimeMillis())))
                            unread.written(at)
                        }
                    }
                    delay(QUEUE_LOOK_MS)
                }
            }
            // stdout closing ends this (the process gone, with or without a `result`): an open stdin never holds the run.
            AiDesk.lines(launch.args, launch.stdin, workDir, launch.env, feed).collect { line ->
                when (line) {
                    is ProcessLine.Out -> {
                        val called = claude.calls
                        val events = if (wire == Wire.CLAUDE_CLI) claude.line(line.text) else codex.line(line.text)
                        val at = clock()
                        told.withLock {
                            unread.line(claude.steps + codex.steps, claude.turnings, claude.calls > called, at)?.let { send(BackendEvent.Taken(it)) }
                        }
                        events.forEach {
                            if (it is BackendEvent.Session) named = true
                            if (it is BackendEvent.TextDelta || it is BackendEvent.ToolSeen || it is BackendEvent.ReasoningDelta) spoke = true
                            send(it)
                        }
                    }
                    is ProcessLine.Exit -> exit = line
                }
                // After its line is read: that line may be its last word.
                if (claude.begun && claude.finished == null) began.complete(Unit)
                if (feed != null && claude.finished != null && !feed.isClosedForSend) {
                    watcher?.cancel()
                    feed.close()
                }
            }
            watcher?.cancel()
            feed?.close()
        }
        return Run(if (wire == Wire.CLAUDE_CLI) claude.finished else codex.finished, exit, spoke, claude.used, named.takeIf { wire != Wire.CLAUDE_CLI })
    }

    companion object {
        /** How often the queue is looked at while Claude Code works. */
        const val QUEUE_LOOK_MS = 300L
    }
}
