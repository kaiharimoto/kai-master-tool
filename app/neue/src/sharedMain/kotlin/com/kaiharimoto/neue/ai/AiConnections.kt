package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.HeldBackend
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.WithheldBackend
import com.kaiharimoto.mastertool.core.ai.crew.Routes
import com.kaiharimoto.mastertool.core.ai.mcp.McpServerCore
import com.kaiharimoto.mastertool.core.ai.memory.Persona
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.SetupStep
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiChatBackend
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiEndpoint
import com.kaiharimoto.mastertool.core.ai.wire.Unreachable
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import com.kaiharimoto.mastertool.core.ai.ClaudeTools

// Ai's connections and their setup, on [AiState]: the wizard, the backend a connection is spoken to through,
// the app's MCP server for a plan's command-line app, keys, and the name.

/**
 * Opens the wizard in the panel, from its start unless it is part-way through. With a
 * connection already made, the start is the connections themselves (1.0.59): use one, or add.
 */
fun AiState.openWizard(adding: Boolean = false) {
    h.neue.showBuilderAiGroups(false)
    if (wizard.step == SetupStep.NAME || adding) {
        wizard.name = ownName
        wizard.saved = configured && !adding
        if (adding && configured) wizard.step = SetupStep.CONNECT
    }
    wizardOpen = true
    historyOpen = false
    if (!prefs.panelOpen) h.neue.update { it.copy(ai = it.ai.copy(panelOpen = true)) }
}

internal fun AiState.backendFor(connection: AiConnection): ModelBackend = synchronized(backendLock) {
    // One at a time (the review of 482e9eb9): Shootout asks from a worker thread while the panel asks on the main one, and
    // two at once made two, the second closing the one the first was about to stream on.
    val key = "${connection.id}:${connection.model}:${connection.baseUrl}:${connection.program}"
    backend?.takeIf { it.first == key }?.let { return it.second }
    val made = newBackend(connection)
    backend?.second?.let(::closeBackend)
    backend = key to made
    made
}

/**
 * A backend of [connection]'s own, never the panel's kept one (an Ai vs Ai match's seats, `docs/phases/C.md` §6): two
 * seats on two connections would otherwise close each other's. The caller closes it when done ([closeBackend]).
 */
internal fun AiState.newBackend(
    connection: AiConnection,
    tools: McpHandle? = null,
    /** Send the run's effort although the provider's wire does not (the harness lab's DeepSeek arms alone, `LabWire`). */
    sendEffort: Boolean = false,
): ModelBackend {
    val provider = Providers.byId(connection.provider) ?: error("Unknown provider ${connection.provider}")
    val made = when (provider.wire) {
        Wire.ANTHROPIC -> AnthropicBackend(secret(connection) ?: error("No key saved for ${provider.label}."), connection.baseUrl)
        Wire.OPENAI_COMPAT -> {
            val base = connection.baseUrl?.takeIf { it.isNotBlank() } ?: provider.baseUrl ?: error("No server address.")
            if (!Providers.plainHttpAllowed(base)) error("${Unreachable.host(base)} is not encrypted; use https, or a server on this machine or network.")
            OpenAiChatBackend(http, OpenAiEndpoint(base, secret(connection), provider.headers, provider.sendsEffort || sendEffort), System::currentTimeMillis)
        }
        Wire.CLAUDE_CLI, Wire.CODEX_CLI -> {
            if (!AiDesk.canRunCli) error("${provider.label} runs on the desktop app only.")
            val program = connection.program ?: error("Set up ${provider.label} again: the app lost where it is installed.")
            // A working folder outside Ai's (1.0.99): nothing of Ai's, and no key, where the CLI is pointed.
            CliBackend(provider.wire, program, CliRun.folder(Platform.dataDir), files.root, tools ?: mcpServer() ?: error("The app could not open its tools to ${provider.label}."))
        }
    }
    // A provider's words are kept with the conversation, in the trace and in the log: no key of the app's goes with them.
    return heldToSettings(connection, WithheldBackend(made, SecretStore::values))
}

/**
 * [made] held to the person's settings as they stand while it answers (B1334): asked nothing more once Ai is off or its
 * connection is removed, and its provider's own web taken away where reaching out is no longer allowed without asking.
 */
internal fun AiState.heldToSettings(connection: AiConnection, made: ModelBackend): ModelBackend {
    fun kept() = prefs.connections.any { it.id == connection.id }
    // One tried before it is kept, or a run's own, was never among them. A run may make its models one after another, so one
    // made after its connection was removed is held as the first was.
    prefs.connections.mapTo(everKept) { it.id }
    val was = connection.id in everKept
    return HeldBackend(
        made,
        ended = {
            when {
                !prefs.enabled -> HeldBackend.AI_OFF
                was && !kept() -> HeldBackend.REMOVED
                else -> null
            }
        },
        web = { prefs.let { p -> ToolTiers.serverWeb(p, connection.heldNow(p)) } },
    )
}

/**
 * The models [c]'s provider offers now (O.3c, routes): its own list; for Claude Code, the names it takes for the newest of each
 * family ("opus", "sonnet", …), since it has no list to read; null when it cannot be read (Codex, the network, no key).
 */
internal suspend fun AiState.listModelsOf(c: AiConnection): List<String>? {
    val p = Providers.byId(c.provider) ?: return null
    return when (p.wire) {
        Wire.CLAUDE_CLI -> Routes.FAMILIES
        Wire.CODEX_CLI -> null
        else -> withContext(Dispatchers.IO) { listModels(p, secret(c).orEmpty(), c.baseUrl ?: p.baseUrl).getOrNull() }
    }
}

/** Whether [connection] is a coding plan's command-line app, which reaches the app's tools over MCP. */
internal fun runsAsCli(connection: AiConnection): Boolean =
    Providers.byId(connection.provider)?.wire.let { it == Wire.CLAUDE_CLI || it == Wire.CODEX_CLI }

/**
 * An MCP server of its own for one piece of work done beside the panel (a course study's step): only [tools], each
 * answered by [call] — so a CLI working on it reaches what that work offers and is answered for it, never the panel's
 * conversation. Null where the app serves no tools (Android). The caller stops it when done.
 */
internal fun AiState.ownMcp(tools: List<ToolSpec>, call: suspend (Part.ToolUse) -> Part.ToolResult): McpHandle? {
    val core = McpServerCore(
        tools = { tools },
        call = call,
        serverName = "neue",
        serverVersion = Platform.version,
        instructions = "The tools of Neue Master Tool for this piece of work only.",
    )
    return AiDesk.startMcp { _, body -> core.handle(body) }
}

/** A backend made by [newBackend], let go. */
internal fun closeBackend(b: ModelBackend) {
    when (b) {
        is HeldBackend -> closeBackend(b.inner)
        is WithheldBackend -> closeBackend(b.inner)
        is AnthropicBackend -> b.close()
    }
}

/** The app's MCP server, started on first use by a CLI. */
private fun AiState.mcpServer(): McpHandle? {
    mcp?.let { return it }
    val core = McpServerCore(
        // What the person turned off is not listed to a CLI either (H.4); AiHost refuses it whatever is called.
        // Ai's word to Claude is never this shared server's (the second review, L6): a run that may speak gets a server of its
        // own (`respond`), and this one neither lists the word nor carries the line.
        tools = { ToolTiers.offered(tools, prefs, runConnection ?: prefs.connection).filter { it.name !in ClaudeTools.names } },
        call = { call -> withContext(Dispatchers.Main) { host.run(call) } },
        serverName = "neue",
        serverVersion = Platform.version,
        instructions = "The tools of Neue Master Tool, a Yu-Gi-Oh! deck builder: read and change its decks, webs, siding plans and settings.",
    )
    mcp = AiDesk.startMcp { _, body -> core.handle(body) }
    return mcp
}

fun AiState.secret(connection: AiConnection): String? = SecretStore.get(secretKey(connection.id))

fun AiState.secretKey(id: String) = "connection:$id"

/** A connection saved and made the one in use, its key (if any) in the secret store; or, with nothing changed, why the key could not be kept. */
fun AiState.connect(connection: AiConnection, key: String?): String? {
    if (!key.isNullOrBlank()) SecretStore.keep(secretKey(connection.id), key.trim())?.let { return it }
    h.neue.update { p ->
        val others = p.ai.connections.filterNot { it.id == connection.id }
        p.copy(ai = p.ai.copy(connections = others + connection, active = connection.id))
    }
    backend = null
    wizardOpen = false
    if (session?.connection != connection.id) newChat()
    return null
}

fun AiState.forget(connectionId: String) {
    SecretStore.remove(secretKey(connectionId))
    h.neue.update { p -> p.copy(ai = p.ai.copy(connections = p.ai.connections.filterNot { it.id == connectionId })) }
    backend = null
}

/** A connection changed in place — its model, its label (quick settings, 1.0.54) — the conversation kept. */
fun AiState.tweak(connectionId: String, change: (AiConnection) -> AiConnection) {
    h.neue.update { p -> p.copy(ai = p.ai.copy(connections = p.ai.connections.map { if (it.id == connectionId) change(it) else it })) }
    backend = null
}

fun AiState.use(connectionId: String) {
    h.neue.update { it.copy(ai = it.ai.copy(active = connectionId)) }
    backend = null
    newChat()
}

fun AiState.rename(to: String) {
    val old = ownName
    val clean = to.trim().take(AiPrefs.MAX_NAME).ifBlank { AiPrefs.DEFAULT_NAME }
    if (clean == old) return
    files.read(Persona.FILE)?.let { files.write(Persona.FILE, Persona.rename(it, old, clean)) }
    h.neue.update { it.copy(ai = it.ai.copy(name = clean)) }
    // The conversation on screen was begun under the old name, and its instructions are
    // never rewritten (the cache): its next message says the new one (1.0.46).
    if (session?.turns?.isNotEmpty() == true) renamedTo = clean
}

/** Ai off: every trace gone, nothing running, nothing listening. */
fun AiState.shutDown() {
    val agents = crews.stopAll()
    val work = listOfNotNull(
        "its answer".takeIf { job?.isActive == true },
        if (agents == 0) null else if (agents == 1) "an agent" else "$agents agents",
        "a course study".takeIf { courses.running },
        "an exam".takeIf { exams.running },
        "Test scores".takeIf { evalJob?.isActive == true },
        "a match".takeIf { h.duelStarted && h.duel.match?.running == true },
        "a trial".takeIf { h.stopTrial() },
    )
    // Whether or not an answer is under way: listening is no part of one.
    shutVoice()
    stop()
    noToCards(null)
    // What else of Ai's asks a model: each would otherwise go on to a mark, a forfeit or a run that says nothing (B1335).
    evalJob?.cancel()
    if (h.duelStarted) h.duel.match?.stop()
    // The study's browser closes too, and nothing waits for a login (1.1.52: it stayed open, Begin still on screen).
    courses.letGo()
    cancelBackground()
    mcp?.stop()
    mcp = null
    backend?.second?.let(::closeBackend)
    backend = null
    wizardOpen = false
    HeldBackend.stopped(name, work)?.let { h.neue.note = Note(it) }
}
