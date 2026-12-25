package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.Withheld
import com.kaiharimoto.mastertool.core.ai.mcp.McpReply
import com.kaiharimoto.neue.platform.DiagnosticLog
import kotlinx.coroutines.channels.ReceiveChannel
import kotlinx.coroutines.flow.Flow
import java.io.File

/**
 * Where Ai's keys are kept: outside the database and outside every export, in
 * `<data>/secrets/` ([SecretFiles], 1.0.99; `<data>/ai/` before), which sync, backups and
 * the CLIs never touch. On the desk, a file only its owner can read (as Hermes keeps
 * `~/.hermes/.env`); on Android, encrypted with a key in the Android Keystore.
 */
expect object SecretStore {
    fun get(key: String): String?
    fun put(key: String, value: String)

    /** [put], for whoever says that it is kept: null once it is, else why not in words, with nothing said elsewhere ([unkept]). */
    fun keep(key: String, value: String): String?
    fun remove(key: String)

    /** [remove], as [keep] is [put]: null once it is gone, else why not in words. */
    fun drop(key: String): String?

    /** Every value kept: none may stand in what the app writes down or shows ([Withheld]). None when they cannot be read. */
    fun values(): Collection<String>
}

/** Why a key was not kept, for the person: the reason itself goes to the log, as it may name a folder of theirs. */
internal fun unkept(why: Throwable): String {
    DiagnosticLog.event("a key was not kept: ${DiagnosticLog.fault(why)}")
    val unread = why.message.orEmpty().startsWith("The keys file could not be read")
    return if (unread) "The keys file could not be read. Nothing was written over it." else "The keys file could not be written."
}

/** A finished command: its exit code and what it printed. */
data class ProcessResult(val exit: Int, val out: String, val err: String) {
    val ok: Boolean get() = exit == 0
}

/** A line a running command printed, or its end. */
sealed interface ProcessLine {
    data class Out(val text: String) : ProcessLine
    data class Exit(val code: Int, val errTail: String) : ProcessLine
}

/** The app's MCP server, while it runs: where the CLIs reach it, and the token they must show. */
interface McpHandle {
    val url: String
    val token: String
    fun stop()
}

/**
 * What only a desktop can do for Ai: run the coding-plan CLIs (`claude`, `codex`)
 * the person installed, open a terminal to sign them in, and serve the app's tools
 * to them over MCP on 127.0.0.1. On Android there are no CLIs to run, and each
 * answers "not here" ([canRunCli] false).
 */
expect object AiDesk {
    val canRunCli: Boolean

    /** An environment variable, where a key may already be (`ANTHROPIC_API_KEY`). */
    fun env(name: String): String?

    /** Where [program] is: [hint] if it runs, else the PATH (the login shell's too), else the usual install folders. */
    suspend fun which(program: String, hint: String? = null): String?

    /** Runs a command to its end (a version, a login status), within [timeoutMs]. */
    suspend fun run(
        args: List<String>,
        stdin: String? = null,
        workDir: File? = null,
        env: Map<String, String> = emptyMap(),
        timeoutMs: Long = 20_000,
    ): ProcessResult

    /**
     * Runs a command, its standard output line by line; cancelling the flow ends the command. [feed] (2026-12): stdin is
     * kept open after [stdin] and each line sent on it is written as it comes, until it is closed — Claude Code reading
     * the person's queued words mid-run. Null: stdin is [stdin] alone, closed at once, as always.
     */
    fun lines(args: List<String>, stdin: String?, workDir: File?, env: Map<String, String>, feed: ReceiveChannel<String>? = null): Flow<ProcessLine>

    /** A terminal window running [command], for a sign-in that wants a person at the keyboard. */
    fun openTerminal(command: String): Boolean

    /** Starts the app's MCP server; [handle] answers each POST. Null where it cannot run. */
    fun startMcp(handle: suspend (authorization: String?, body: String) -> McpReply): McpHandle?
}
