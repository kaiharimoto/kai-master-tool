package com.kaiharimoto.mastertool.core.ai.cli

import com.kaiharimoto.mastertool.core.ai.wire.ProviderTrouble
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull

/**
 * The coding-plan CLIs, driven headlessly: Claude Code (`claude -p`) and Codex
 * (`codex exec`). Each runs its own agent loop and reaches the app's tools through
 * the app's MCP server, named [MCP_NAME]; the app reads the CLI's event stream
 * line by line. Their shell and file tools are never offered — only the app's own
 * tools and web search — because Ai's job is the app, not the computer. And their
 * web tools only when the app offered the turn its own ([CliWeb]): a conversation
 * that bars the web (From first principles) bars the CLI's too.
 *
 * The flags are the ones the CLIs print in `--help` (claude 2.1, codex 0.159);
 * the wizard shows the version it found so a mismatch is easy to see.
 */
object CliNames {
    const val MCP_NAME = "neue"

    /** The prefix a CLI puts before the app's tools. */
    const val CLAUDE_PREFIX = "mcp__${MCP_NAME}__"
}

/**
 * Which of a CLI's own web tools a turn may use: those whose twins the app offered it,
 * `web_search` and `web_fetch`. The CLIs search and read the web themselves, past the app's
 * tools, so without this a mode that closes the web (From first principles) or a helper kept
 * to cards and numbers (the fact-check) would have it open anyway. None unless offered.
 */
data class CliWeb(val search: Boolean = false, val fetch: Boolean = false) {
    companion object {
        val NONE = CliWeb()

        /** From the names of the tools the turn offers. */
        fun offered(tools: Collection<String>) = CliWeb(search = "web_search" in tools, fetch = "web_fetch" in tools)

        /**
         * A turn's: the CLI's own web tools only where the turn may reach the web on the provider's side
         * ([TurnRequest.serverWeb]) — never when the person asked to be asked first, since the app never sees those calls.
         * The app's own `web_search`/`web_fetch` stay on its MCP server, where `AiHost` asks or refuses.
         */
        fun forTurn(request: TurnRequest): CliWeb = if (request.serverWeb) offered(request.tools.map { it.name }) else NONE

        /**
         * Whether the provider's own web is in the hands of a turn on [provider] offered [tools], where the person's word and the
         * run's profile leave it open ([open]): Anthropic's server tools and the CLIs' own stand in for the app's `web_search`
         * and `web_fetch`, and an OpenAI-compatible endpoint has none. What an agent's request is given and what marks it as
         * reading outside from its start are both this answer. A provider this build does not know is taken to have one.
         */
        fun inHands(provider: String, tools: Collection<String>, open: Boolean): Boolean =
            open && Providers.byId(provider)?.wire != Wire.OPENAI_COMPAT && offered(tools) != NONE

        /**
         * Whether [model] reads the web by itself, asked or not and with no tool of the app's: OpenRouter's `:online`,
         * Perplexity's, OpenAI's search and research models, Groq's compound ones. Read off its name, the only thing that says
         * so; what it writes is marked as read outside. OpenRouter also lets a person turn web search on for a whole account:
         * nothing that comes back says so, and the app cannot see it.
         */
        fun byItself(model: String): Boolean = model.lowercase().let { m -> SEARCHERS.any { it in m } }

        private val SEARCHERS = listOf(":online", "perplexity/", "sonar", "-search", "deep-research", "compound")
    }
}

/** One launch of a CLI: the program's arguments, what to write to its stdin, and its environment. */
data class CliLaunch(
    val args: List<String>,
    val stdin: String,
    val env: Map<String, String> = emptyMap(),
)

/**
 * A conversation carried into a fresh CLI session (1.0.99). The CLIs moved out of Ai's folder into a working folder
 * of their own, and Claude Code files its conversations by working folder, so `--resume` there cannot find one begun
 * in the old folder. Its words then go to a new session with the new message, and the session id that comes back
 * carries the conversation on from there.
 */
object CliCarry {
    /** At most this many characters of the earlier conversation are carried, the newest kept. */
    const val CAP = 60_000

    /** Whether [text] (a failed run's message or its error output) is Claude Code's "No conversation found …". */
    fun lostSession(text: String?): Boolean = text != null && "no conversation found" in text.lowercase()

    /**
     * [message] with the words of [history] before it: the person's and Ai's text only, no tool traffic or
     * context, newest kept within [cap]. What the supervisor, a schedule or Claude said is by their name, never the person's. Only [message] when nothing was said before.
     */
    fun message(history: List<ChatTurn>, message: String, cap: Int = CAP): String {
        val current = history.indexOfLast { it.role == Role.USER && !it.isToolResults }
        val earlier = (if (current >= 0) history.take(current) else history)
            .filter { !it.isToolResults && it.text.isNotBlank() }
            .map { (if (it.role != Role.USER) "Ai" else it.by.ifEmpty { "Person" }) + ": " + it.text.trim() }
        val kept = ArrayDeque<String>()
        var size = 0
        for (line in earlier.asReversed()) {
            if (size + line.length > cap) break
            kept.addFirst(line)
            size += line.length + 2
        }
        if (kept.isEmpty()) return message
        return "<earlier_conversation>\nWhat was said before this message, carried over from an earlier session:\n\n" +
            kept.joinToString("\n\n") + "\n</earlier_conversation>\n\n" + message
    }

    /**
     * What the person said before the last message that the program never took up (B470): the run was stopped, or ended, before.
     * Its own conversation may not hold it, so it goes with the next message. One it had begun on ([taken]) never does, though
     * Ai had said no word yet: it may have carried it out.
     */
    fun unheard(history: List<ChatTurn>): List<ChatTurn> =
        history.takeLastWhile { it.role != Role.ASSISTANT }.filter { !it.isToolResults }.dropLast(1).filter { !it.taken }

    /** [turns] with what was said since Ai's last word marked as taken up by the program, but for the last [left] of it. */
    fun taken(turns: List<ChatTurn>, left: Int = 0): List<ChatTurn> {
        val since = turns.indexOfLast { it.role == Role.ASSISTANT } + 1
        val up = (since until turns.size).filter { !turns[it].isToolResults }.dropLast(left).toSet()
        return turns.mapIndexed { i, t -> if (i in up && !t.taken) t.copy(taken = true) else t }
    }

    /**
     * [turns] with Ai's [answer] in its place (B470): before the queued words at the end that the program never took up, since
     * it was said without them. After them, they would pass for heard, and nobody would ever tell the program.
     */
    fun answered(turns: List<ChatTurn>, answer: ChatTurn): List<ChatTurn> {
        val waiting = turns.takeLastWhile { it.role == Role.USER && !it.isToolResults && it.hasQueued && !it.taken }.size
        return turns.dropLast(waiting) + answer + turns.takeLast(waiting)
    }
}

object ClaudeCli {
    /**
     * `claude -p`, reading the prompt from stdin (a long prompt on the command line
     * breaks on Windows), streaming JSON with partial messages so text arrives as it
     * is written. [systemFile] holds the instructions and [mcpFile] the app's server.
     */
    fun launch(
        program: String,
        prompt: String,
        systemFile: String,
        mcpFile: String,
        model: String,
        effort: String,
        resume: String?,
        images: List<Part.Image> = emptyList(),
        web: CliWeb = CliWeb.NONE,
        /** Its turns' limit ([TurnRequest.maxTurns]), passed as `--max-turns`; none when null. */
        maxTurns: Int? = null,
        /**
         * stdin as stream-json even with no picture (2026-12): kept open, the person's queued words are written to it as
         * user messages and taken at the run's next step — proven on 2.1.336.
         */
        streamInput: Boolean = false,
    ): CliLaunch = CliLaunch(
        args = buildList {
            add(program)
            add("-p")
            addAll(listOf("--output-format", "stream-json", "--verbose", "--include-partial-messages"))
            // A message with pictures (1.0.55) goes in as one stream-json user message, which
            // can carry image blocks; a message of words stays plain text on stdin.
            if (streamInput || images.any { it.data != null }) addAll(listOf("--input-format", "stream-json"))
            addAll(listOf("--system-prompt-file", systemFile))
            addAll(listOf("--mcp-config", mcpFile, "--strict-mcp-config"))
            // Of Claude Code's own tools at most web search and fetch, and only those the turn was
            // offered; the app's through MCP. An empty --tools turns every built-in tool off — written
            // `--tools=`, since an empty argument goes to the program as `""` and Windows' .cmd shims
            // mangle quotes — and the barred ones are disallowed by name too, so they are not even described.
            val own = listOfNotNull("WebSearch".takeIf { web.search }, "WebFetch".takeIf { web.fetch })
            if (own.isEmpty()) add("--tools=") else addAll(listOf("--tools", own.joinToString(",")))
            addAll(listOf("--allowedTools", (listOf("mcp__${CliNames.MCP_NAME}") + own).joinToString(",")))
            val barred = listOf("WebSearch", "WebFetch") - own.toSet()
            if (barred.isNotEmpty()) addAll(listOf("--disallowedTools", barred.joinToString(",")))
            // Nobody is at the terminal to answer a prompt: anything not allowed is refused.
            addAll(listOf("--permission-prompts", "none"))
            if (model.isNotBlank()) addAll(listOf("--model", model))
            if (effort.isNotBlank()) addAll(listOf("--effort", effort))
            if (!resume.isNullOrBlank()) addAll(listOf("--resume", resume))
            if (maxTurns != null) addAll(listOf("--max-turns", maxTurns.toString()))
        },
        stdin = if (streamInput || images.any { it.data != null }) userLine(prompt, images) else prompt,
        // A question to the person (ask_user) waits on them through MCP: half an hour, not a minute (1.0.63).
        env = mapOf("MCP_TOOL_TIMEOUT" to TOOL_WAIT_MS.toString()),
    )

    /** How long a tool call through MCP may wait: a person typing an answer to Ai's question. */
    const val TOOL_WAIT_MS = 30 * 60 * 1000L

    /** One stream-json user message: the words, then each picture as a base64 image block. */
    fun userLine(prompt: String, images: List<Part.Image>): String =
        kotlinx.serialization.json.buildJsonObject {
            put("type", kotlinx.serialization.json.JsonPrimitive("user"))
            put("message", kotlinx.serialization.json.buildJsonObject {
                put("role", kotlinx.serialization.json.JsonPrimitive("user"))
                put("content", kotlinx.serialization.json.buildJsonArray {
                    if (prompt.isNotBlank()) add(kotlinx.serialization.json.buildJsonObject {
                        put("type", kotlinx.serialization.json.JsonPrimitive("text"))
                        put("text", kotlinx.serialization.json.JsonPrimitive(prompt))
                    })
                    images.forEach { img ->
                        val data = img.data ?: return@forEach
                        add(kotlinx.serialization.json.buildJsonObject {
                            put("type", kotlinx.serialization.json.JsonPrimitive("image"))
                            put("source", kotlinx.serialization.json.buildJsonObject {
                                put("type", kotlinx.serialization.json.JsonPrimitive("base64"))
                                put("media_type", kotlinx.serialization.json.JsonPrimitive(img.mime))
                                put("data", kotlinx.serialization.json.JsonPrimitive(data))
                            })
                        })
                    }
                })
            })
        }.toString() + "\n"

    /** The MCP configuration file's contents: the app's server over HTTP with its token. */
    fun mcpConfig(url: String, token: String): String =
        """{"mcpServers":{"${CliNames.MCP_NAME}":{"type":"http","url":"$url","headers":{"Authorization":"Bearer $token"}}}}"""

    /** `claude auth status`, read: logged in or not. Null when the output is not what it prints. */
    fun loggedIn(statusOutput: String): Boolean? = runCatching {
        val o = Json.parseToJsonElement(statusOutput.substring(statusOutput.indexOf('{'))).jsonObject
        o["loggedIn"]?.jsonPrimitive?.booleanOrNull
    }.getOrNull()
}

/**
 * Reads Claude Code's `stream-json`: `system` (init, with the session and whether
 * the app's MCP server connected), `stream_event` (text as it is written),
 * `assistant` (whole messages, with tool calls), `user` (tool results) and
 * `result` (the end, with the cost).
 */
class ClaudeStream {
    private val json = Json { ignoreUnknownKeys = true }
    private val text = StringBuilder()

    /**
     * The words as Claude Code's whole-message snapshots give them: what the answer is
     * committed as. The deltas are only for the eye while it streams, so a delta lost on
     * the way can show for a moment but never stays in the conversation (1.0.46).
     */
    private val said = StringBuilder()
    private var streamedThisMessage = false
    private var needsBreak = false
    private var result: BackendEvent? = null

    /**
     * The model Claude Code says it runs (2026-12): `system`/`init`'s `model`, then each `assistant` message's
     * `message.model` (proven on 2.1.336: `"model":"claude-haiku-5-5"` for `--model haiku`). Read tolerantly: absent is "".
     */
    var served: String = ""
        private set

    /** The usage so far: a message taken after a `result` starts another turn with a `result` of its own (2026-12). */
    private var spent: Usage? = null

    /** What it used, where it ended in an error: its result says so all the same (B468). */
    val used: Usage? get() = spent?.takeIf { result is BackendEvent.Failed }

    /** How often the model has begun on something: a message of its own, whether words or a call. */
    var steps: Int = 0
        private set

    /** Its messages are told as they begin: the whole of one, told as it ends, is no beginning then. */
    private var begins = false

    /**
     * How often what it reads next was settled anew: a tool's answer, or the end of an answer. Words written to it are read
     * with the first message that begins after one of these, and never by the message under way (B470).
     */
    var turnings: Int = 0
        private set

    /** How often it called a tool, the app's own among them, which no [BackendEvent.ToolSeen] tells of (B1216). */
    var calls: Int = 0
        private set

    /** The plan said no more for now (`rate_limit_event`, `rejected`): its own word, never the model's. */
    private var limited = false

    val finished: BackendEvent? get() = result

    /**
     * Whether the model has begun to answer: somebody is signed in and the conversation is there. The app's own first line
     * (`init`) does not say so, nor does a message of its own words ([OWN_WORDS]): no login, a limit reached.
     */
    var begun = false
        private set

    /** Words arriving: a new message's first words start a new paragraph. */
    private fun words(it: String, out: MutableList<BackendEvent>) {
        if (needsBreak && text.isNotEmpty()) {
            text.append("\n\n")
            out += BackendEvent.TextDelta("\n\n")
        }
        needsBreak = false
        text.append(it)
        out += BackendEvent.TextDelta(it)
    }

    fun line(raw: String): List<BackendEvent> {
        val line = raw.trim()
        if (!line.startsWith("{")) return emptyList()
        val o = runCatching { json.parseToJsonElement(line).jsonObject }.getOrNull() ?: return emptyList()
        val out = mutableListOf<BackendEvent>()
        when (o.str("type")) {
            "system" -> if (o.str("subtype") == "init") {
                o.str("session_id")?.let { out += BackendEvent.Session(it) }
                o.str("model")?.takeIf { it.isNotBlank() }?.let { served = it }
                val servers = o["mcp_servers"] as? JsonArray
                val ours = servers?.mapNotNull { it as? JsonObject }?.firstOrNull { it.str("name") == CliNames.MCP_NAME }
                val status = ours?.str("status")
                if (ours != null && status != "connected") {
                    out += BackendEvent.Status("The app's tools did not connect to Claude Code ($status). The assistant can talk but not act.")
                }
            }
            "rate_limit_event" -> limited = (o["rate_limit_info"] as? JsonObject)?.str("status") == "rejected" &&
                // Going on by what the person pays beyond the plan: it is not held up.
                (o["rate_limit_info"] as? JsonObject)?.get("isUsingOverage")?.let { (it as? JsonPrimitive)?.booleanOrNull } != true
            "stream_event" -> {
                begun = true
                val event = o["event"] as? JsonObject
                when (event?.str("type")) {
                    "message_start" -> {
                        streamedThisMessage = false
                        begins = true
                        steps++
                    }
                    "content_block_delta" -> {
                        val delta = event["delta"] as? JsonObject
                        // Its thinking as it thinks, for the chat (1.0.47).
                        if (delta?.str("type") == "thinking_delta") delta.str("thinking")?.takeIf { it.isNotEmpty() }?.let { out += BackendEvent.ReasoningDelta(it) }
                        if (delta?.str("type") == "text_delta") {
                            delta.str("text")?.takeIf { it.isNotEmpty() }?.let {
                                streamedThisMessage = true
                                words(it, out)
                            }
                        }
                    }
                }
            }
            "assistant" -> {
                val message = o["message"] as? JsonObject
                message?.str("model")?.takeIf { it.isNotBlank() && it != OWN_WORDS }?.let { served = it }
                val content = message?.get("content") as? JsonArray
                if (message != null && message.str("model") != OWN_WORDS) {
                    begun = true
                    if (!begins) steps++
                }
                content?.mapNotNull { it as? JsonObject }?.forEach { block ->
                    when (block.str("type")) {
                        "text" -> block.str("text")?.takeIf { it.isNotBlank() }?.let { whole ->
                            if (said.isNotEmpty()) said.append("\n\n")
                            said.append(whole.trim())
                            // Whole text on screen only when it did not already stream in pieces.
                            if (!streamedThisMessage) words(whole, out)
                        }
                        "tool_use" -> {
                            calls++
                            val name = block.str("name") ?: ""
                            // The app's own tools are shown by the app as it runs them.
                            if (!name.startsWith(CliNames.CLAUDE_PREFIX)) {
                                out += BackendEvent.ToolSeen(name, summarise(block["input"] as? JsonObject))
                            }
                        }
                    }
                }
                // A new message may follow; its text is a paragraph of its own.
                needsBreak = true
                streamedThisMessage = false
            }
            "user" -> turnings++
            "result" -> {
                turnings++
                val isError = o["is_error"]?.jsonPrimitive?.booleanOrNull == true || o.str("subtype")?.startsWith("error") == true
                val said = o.str("result").orEmpty()
                val usage = (o["usage"] as? JsonObject)?.let { u ->
                    Usage(
                        input = u.long("input_tokens"),
                        output = u.long("output_tokens"),
                        cacheRead = u.long("cache_read_input_tokens"),
                        cacheWrite = u.long("cache_creation_input_tokens"),
                        costUsd = o["total_cost_usd"]?.jsonPrimitive?.doubleOrNull,
                    )
                // Tokens are each turn's own, the cost the process's so far (2.1.336): summed, and the latest cost.
                }?.let { u -> spent?.let { (it + u).copy(costUsd = u.costUsd ?: it.costUsd) } ?: u }
                if (usage != null) spent = usage
                // Out of the turns it was given (B467): what it said until then stands, and is said to be cut short.
                result = if (o.str("subtype") == OUT_OF_TURNS) {
                    BackendEvent.Finished(StopReason.MAX_TOKENS, turn = null, usage = usage, text = this.said.toString().ifBlank { text.toString().trim() }.ifBlank { said }, served = served)
                } else if (isError) {
                    val why = (o["errors"] as? JsonArray)?.firstNotNullOfOrNull { (it as? JsonPrimitive)?.contentOrNull?.takeIf(String::isNotBlank) }
                    val message = said.ifBlank { why ?: o.str("subtype") ?: "Claude Code stopped with an error." }
                    val (words, passes) = ProviderTrouble.ofAProgram(message)
                    BackendEvent.Failed(words, auth = looksLikeAuth(message), retryable = limited || passes)
                } else {
                    BackendEvent.Finished(StopReason.END, turn = null, usage = usage, text = this.said.toString().ifBlank { text.toString().trim() }.ifBlank { said }, served = served)
                }
            }
        }
        return out
    }

    companion object {
        /** The model Claude Code names for what it says itself, where no model answered. */
        private const val OWN_WORDS = "<synthetic>"

        /** How it says that it came to `--max-turns`; it gives no words of its own then. */
        private const val OUT_OF_TURNS = "error_max_turns"

        fun looksLikeAuth(message: String): Boolean {
            val m = message.lowercase()
            return "/login" in m || "log in" in m || "logged in" in m || "invalid api key" in m ||
                "authentication" in m || "unauthorized" in m || "oauth" in m
        }
    }
}

object CodexCli {
    /**
     * `codex exec --json`, the prompt on stdin (`-`), in a read-only sandbox in the
     * app's own folder, never asking for approval (no one is there to give it), with
     * the app's MCP server, and live web search when the turn was offered `web_search`
     * ([CliWeb]). The token is read from [TOKEN_ENV].
     */
    fun launch(
        program: String,
        prompt: String,
        workDir: String,
        mcpUrl: String,
        token: String,
        model: String,
        effort: String,
        resume: String?,
        /** Pictures the message carries (1.0.55), as files Codex reads itself. */
        imageFiles: List<String> = emptyList(),
        web: CliWeb = CliWeb.NONE,
    ): CliLaunch {
        // Values without quotes: Codex reads a value that is not TOML as a plain string, and
        // a quote is the one thing Windows' .cmd shims mangle on the way to the program.
        val config = listOf(
            "approval_policy=never",
            // `codex exec` has no --search; the setting is how live web search is turned on there,
            // and off. Its search reads pages as well, so it follows the app's web_search.
            "web_search=" + if (web.search) "live" else "disabled",
            "mcp_servers.${CliNames.MCP_NAME}.url=$mcpUrl",
            "mcp_servers.${CliNames.MCP_NAME}.bearer_token_env_var=$TOKEN_ENV",
            "mcp_servers.${CliNames.MCP_NAME}.tool_timeout_sec=1800",
        ) + (if (effort.isNotBlank()) listOf("model_reasoning_effort=$effort") else emptyList())
        return CliLaunch(
            args = buildList {
                add(program)
                add("exec")
                add("--json")
                add("--skip-git-repo-check")
                addAll(listOf("-s", "read-only"))
                addAll(listOf("-C", workDir))
                config.forEach { addAll(listOf("-c", it)) }
                if (model.isNotBlank()) addAll(listOf("-m", model))
                // `--image` takes several values; the `=` form keeps it from swallowing the `-` after.
                if (imageFiles.isNotEmpty()) add("--image=" + imageFiles.joinToString(","))
                if (!resume.isNullOrBlank()) {
                    add("resume")
                    add(resume)
                }
                add("-")
            },
            stdin = prompt,
            env = mapOf(TOKEN_ENV to token),
        )
    }

    const val TOKEN_ENV = "NEUE_MCP_TOKEN"

    /** `codex login status`, read: its exit code is the answer, and "Logged in" the words. */
    fun loggedIn(exitCode: Int, output: String): Boolean = exitCode == 0 && "not logged in" !in output.lowercase()
}

/**
 * Reads Codex's `--json` lines: `thread.started` (the session), `item.*` (messages,
 * reasoning, tool calls, errors), `turn.completed` (with usage) and `turn.failed`.
 */
class CodexStream {
    private val json = Json { ignoreUnknownKeys = true }
    private val text = StringBuilder()
    private var result: BackendEvent? = null
    private var lastError: String? = null

    /** How often it has begun on something: words, a thought or a call. Not at `turn.started`: nothing has come of what it was sent yet, and
     * whether its thread holds it is not known. */
    var steps: Int = 0
        private set

    val finished: BackendEvent? get() = result ?: lastError?.let { e -> ProviderTrouble.ofAProgram(e).let { (words, passes) -> BackendEvent.Failed(words, auth = ClaudeStream.looksLikeAuth(e), retryable = LIMIT in e || passes) } }

    fun line(raw: String): List<BackendEvent> {
        val line = raw.trim()
        if (!line.startsWith("{")) return emptyList()
        val o = runCatching { json.parseToJsonElement(line).jsonObject }.getOrNull() ?: return emptyList()
        val out = mutableListOf<BackendEvent>()
        when (o.str("type")) {
            "thread.started" -> o.str("thread_id")?.let { out += BackendEvent.Session(it) }
            "item.started", "item.updated", "item.completed" -> {
                val item = o["item"] as? JsonObject ?: return out
                val done = o.str("type") == "item.completed"
                if (item.str("type") != "error") steps++
                when (item.str("type")) {
                    "agent_message" -> if (done) item.str("text")?.takeIf { it.isNotBlank() }?.let {
                        if (text.isNotEmpty()) {
                            text.append("\n\n")
                            out += BackendEvent.TextDelta("\n\n")
                        }
                        text.append(it)
                        out += BackendEvent.TextDelta(it)
                    }
                    "reasoning" -> if (!done) out += BackendEvent.Status("Thinking")
                    "web_search" -> if (!done) out += BackendEvent.ToolSeen("web_search", item.str("query") ?: "")
                    "mcp_tool_call" -> if (!done && item.str("server") != CliNames.MCP_NAME) {
                        out += BackendEvent.ToolSeen(item.str("tool") ?: "tool", item.str("server") ?: "")
                    }
                    "command_execution" -> if (!done) out += BackendEvent.ToolSeen("command", item.str("command") ?: "")
                    "error" -> item.str("message")?.let { out += BackendEvent.Status(it.take(200)) }
                }
            }
            "error" -> o.str("message")?.let { message ->
                lastError = message
                if (message.startsWith("Reconnecting")) out += BackendEvent.Status(message.substringBefore(" (").trim())
            }
            "turn.completed" -> {
                val u = o["usage"] as? JsonObject
                result = BackendEvent.Finished(
                    StopReason.END,
                    turn = null,
                    usage = u?.let { Usage(input = it.long("input_tokens") - it.long("cached_input_tokens"), output = it.long("output_tokens"), cacheRead = it.long("cached_input_tokens")) },
                    text = text.toString().trim(),
                )
            }
            "turn.failed" -> {
                val message = (o["error"] as? JsonObject)?.str("message") ?: lastError ?: "Codex stopped with an error."
                val (words, passes) = ProviderTrouble.ofAProgram(message)
                result = BackendEvent.Failed(words, auth = ClaudeStream.looksLikeAuth(message) || "401" in message, retryable = LIMIT in message || passes)
            }
        }
        return out
    }

    private companion object {
        /** How Codex says that the plan's limit is met: its own error's words, never the model's. */
        const val LIMIT = "hit your usage limit"
    }
}

private fun JsonObject.str(key: String): String? = (this[key] as? JsonPrimitive)?.contentOrNull

private fun JsonObject.long(key: String): Long = (this[key] as? JsonPrimitive)?.longOrNull ?: 0

/** A tool call's input in a few words, for its line in the chat. */
internal fun summarise(input: JsonObject?): String {
    if (input == null) return ""
    val first = listOf("query", "url", "prompt", "command").firstNotNullOfOrNull { (input[it] as? JsonPrimitive)?.contentOrNull }
    return (first ?: input.toString()).take(120)
}
