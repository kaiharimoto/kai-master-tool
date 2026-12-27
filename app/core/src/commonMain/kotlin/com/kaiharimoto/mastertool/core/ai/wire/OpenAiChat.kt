package com.kaiharimoto.mastertool.core.ai.wire

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.QueuedWords
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import io.ktor.client.HttpClient
import io.ktor.client.plugins.timeout
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.preparePost
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsChannel
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.content.TextContent
import io.ktor.http.isSuccess
import io.ktor.utils.io.readUTF8Line
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import kotlin.random.Random

/**
 * Where an OpenAI-compatible Chat Completions endpoint is: OpenAI itself, Google's
 * Gemini (its OpenAI-compatible door), OpenRouter, Ollama, LM Studio, or any server
 * that speaks the same shape.
 */
data class OpenAiEndpoint(
    /** Up to and including `/v1` (or the provider's equivalent), no trailing slash. */
    val baseUrl: String,
    val apiKey: String? = null,
    /** Extra headers (OpenRouter's attribution). */
    val headers: Map<String, String> = emptyMap(),
    /** Sends `reasoning_effort` (OpenAI's reasoning models); others reject or ignore it. */
    val sendsEffort: Boolean = false,
    /** Asks for usage in the stream (`stream_options`); a few local servers refuse the field. */
    val streamUsage: Boolean = true,
    /** Which provider it is where the wire must differ ([WireDialect]), read from [baseUrl]'s host. */
    val dialect: String = WireDialect.of(baseUrl),
)

/** The request body and the stream's reading, apart from HTTP, so both are tested on their own. */
object OpenAiWire {
    val json = Json { ignoreUnknownKeys = true; explicitNulls = false }

    /** How the app's context is set apart from the person's words in a user message. */
    fun contextBlock(text: String) = "<app_context>\n$text\n</app_context>"

    fun body(request: TurnRequest, endpoint: OpenAiEndpoint): JsonObject = buildJsonObject {
        put("model", request.model)
        put("stream", true)
        if (endpoint.streamUsage) putJsonObject("stream_options") { put("include_usage", true) }
        if (endpoint.sendsEffort && request.effort.isNotBlank()) put("reasoning_effort", request.effort)
        put("messages", messages(request.system, request.history, endpoint.dialect, tools = request.tools.isNotEmpty()))
        if (request.tools.isNotEmpty()) {
            putJsonArray("tools") {
                request.tools.forEach { tool ->
                    add(buildJsonObject {
                        put("type", "function")
                        putJsonObject("function") {
                            put("name", tool.name)
                            put("description", tool.description)
                            put("parameters", tool.schema)
                        }
                    })
                }
            }
            put("tool_choice", "auto")
        }
    }

    /**
     * The conversation in OpenAI's shape. To [dialect]'s own provider go back what it asked to be given back (provider mix,
     * 2026-12): DeepSeek's `reasoning_content` on every assistant turn when the request carries tools, and Gemini's own keys
     * on the calls and messages it wrote — each only to the kind of provider that wrote it ([ChatTurn.wireFrom],
     * [Part.ToolUse.extraFrom]), never to another.
     */
    fun messages(system: String, history: List<ChatTurn>, dialect: String = "", tools: Boolean = false): JsonArray = buildJsonArray {
        if (system.isNotBlank()) add(buildJsonObject { put("role", "system"); put("content", system) })
        history.forEach { turn ->
            when (turn.role) {
                Role.USER -> {
                    // Tool results are messages of their own, one per call, in order.
                    turn.toolResults.forEach { r ->
                        add(buildJsonObject {
                            put("role", "tool")
                            put("tool_call_id", r.id)
                            // The person's queued words inside the tool message (2026-12): a strict server refuses a user
                            // message straight after tool messages.
                            put("content", QueuedWords.appended(if (r.isError) "Error: ${r.content}" else r.content, r.queued))
                        })
                    }
                    val words = turn.parts.mapNotNull {
                        when (it) {
                            is Part.Context -> contextBlock(it.text)
                            is Part.Text -> it.text
                            is Part.Image -> if (it.data == null) it.missing else null
                            else -> null
                        }
                    }
                    val pictures = turn.images.filter { it.data != null }
                    when {
                        // A turn with pictures (1.0.55) is a list of parts; a turn of words stays one
                        // string, byte for byte what it always was.
                        pictures.isNotEmpty() -> add(buildJsonObject {
                            put("role", "user")
                            putJsonArray("content") {
                                if (words.isNotEmpty()) add(buildJsonObject { put("type", "text"); put("text", words.joinToString("\n\n")) })
                                pictures.forEach { p ->
                                    add(buildJsonObject {
                                        put("type", "image_url")
                                        putJsonObject("image_url") { put("url", "data:${p.mime};base64,${p.data}") }
                                    })
                                }
                            }
                        })
                        words.isNotEmpty() -> add(buildJsonObject { put("role", "user"); put("content", words.joinToString("\n\n")) })
                    }
                }
                // A turn that was all thought (a cut-off <think>, a filtered answer) has nothing to send, and
                // {content: null} with no tool_calls is refused by every OpenAI-compatible server (1.0.97).
                Role.ASSISTANT -> if (turn.text.isNotEmpty() || turn.toolUses.isNotEmpty()) add(buildJsonObject {
                    put("role", "assistant")
                    val text = turn.text
                    if (text.isNotEmpty()) put("content", text) else put("content", JsonNull)
                    // DeepSeek with tools: every assistant turn's reasoning back, its own; a turn it did not write (another
                    // provider's, or one kept before this build) has none to give, and is sent an empty one.
                    if (dialect == WireDialect.DEEPSEEK && tools) {
                        put("reasoning_content", if (turn.wireFrom == WireDialect.DEEPSEEK) turn.reasoning.orEmpty() else "")
                    }
                    // Gemini: the message's own keys, verbatim, to Gemini alone.
                    if (dialect == WireDialect.GEMINI && turn.wireFrom == WireDialect.GEMINI) {
                        turn.extra?.forEach { (k, v) -> if (k !in STANDARD_MESSAGE) put(k, v) }
                    }
                    val calls = turn.toolUses
                    if (calls.isNotEmpty()) {
                        putJsonArray("tool_calls") {
                            calls.forEach { c ->
                                add(buildJsonObject {
                                    put("id", c.id)
                                    put("type", "function")
                                    putJsonObject("function") {
                                        put("name", c.name)
                                        put("arguments", c.input.toString())
                                    }
                                    // The call's own keys (Gemini's thought signature), verbatim, on this call, to its own kind alone.
                                    if (dialect.isNotEmpty() && c.extraFrom == dialect && dialect == WireDialect.GEMINI) {
                                        c.extra?.forEach { (k, v) -> if (k !in STANDARD_CALL) put(k, v) }
                                    }
                                })
                            }
                        }
                    }
                })
            }
        }
    }

    /** A tool call's keys the wire writes itself: anything else on a call is the provider's own ([Part.ToolUse.extra]). */
    val STANDARD_CALL = setOf("index", "id", "type", "function")

    /** A message's (or stream delta's) keys the wire reads or writes itself; anything else is the provider's own. */
    val STANDARD_MESSAGE = setOf("role", "content", "reasoning_content", "reasoning", "tool_calls", "refusal", "function_call", "annotations", "audio", "name", "tool_call_id")

    /** [b] merged into [a]: objects key by key, deeper objects merged, anything else the later piece's. */
    fun merge(a: JsonObject?, b: JsonObject): JsonObject {
        if (a == null) return b
        val out = LinkedHashMap<String, kotlinx.serialization.json.JsonElement>(a)
        b.forEach { (k, v) ->
            val was = out[k]
            out[k] = if (was is JsonObject && v is JsonObject) merge(was, v) else v
        }
        return JsonObject(out)
    }

    /** The model ids a `/models` answer lists. */
    fun modelIds(body: String): List<String> = runCatching {
        val root = json.parseToJsonElement(body)
        val list = (root as? JsonObject)?.get("data") ?: (root as? JsonObject)?.get("models") ?: root
        (list as? JsonArray)?.mapNotNull { item ->
            val o = item as? JsonObject ?: return@mapNotNull (item as? JsonPrimitive)?.contentOrNull
            (o["id"] ?: o["name"] ?: o["model"])?.jsonPrimitive?.contentOrNull?.removePrefix("models/")
        } ?: emptyList()
    }.getOrDefault(emptyList())

    /** The error a failed answer carries, in words. Google sends its own inside a list of one. */
    fun errorMessage(status: Int, body: String): String {
        return ProviderTrouble.worded("HTTP $status", status, ProviderTrouble.said(body), ProviderTrouble.noCreditIn(status, body))
    }
}

/**
 * Reads a Chat Completions stream line by line (`data: {…}`), putting the text and
 * the tool calls — which arrive in pieces, keyed by index — back together.
 */
class OpenAiStream(
    private val newId: () -> String = { callId(LAUNCH, idCounter++) },
    /** Which provider is answering ([WireDialect]): what of its own fields the answer keeps to send back. */
    private val dialect: String = "",
) {
    private val text = StringBuilder()
    private class Call(var id: String? = null, var name: String = "", val args: StringBuilder = StringBuilder(), var extra: JsonObject? = null)

    /** The reasoning the provider sent apart (`reasoning_content`), kept whole for DeepSeek, which wants it back. */
    private val reasoning = StringBuilder()

    /** The message's own keys beyond the standard ones, merged across the stream (kept for Gemini). */
    private var messageExtra: JsonObject? = null

    /** The calls in the order they began, and the one each index stands for now. */
    private val calls = mutableListOf<Call>()
    private val at = HashMap<Int, Call>()
    private var finish: String? = null

    /** Whether the server said the answer is over: `[DONE]`, after which nothing comes, though the connection may stay open. */
    var done = false
        private set

    /** How far it has come: what a failure says it had cost. */
    val soFar = AnswerSoFar()

    /** The model the server says answered, from any chunk's `model` (2026-12); empty when none says. */
    private var served: String = ""
    private var error: String? = null
    private var passing: Int? = null
    private var noCredit = false

    /** An event's `data:` lines so far: servers may split one JSON over several (SSE joins them). */
    private val pending = StringBuilder()

    /** `<think>` spans (DeepSeek, Qwen and other local models) kept out of the answer's words. */
    private val think = ThinkSplitter()

    /** What one line of the stream adds, as events to pass on (text as it comes). */
    fun line(raw: String): List<BackendEvent> {
        val line = raw.trim()
        if (line.isEmpty()) {
            // A blank line ends an event: whatever it held is read now, or let go.
            val held = pending.toString()
            pending.clear()
            return if (held.isBlank()) emptyList() else chunk(held) ?: emptyList()
        }
        if (!line.startsWith("data:")) return emptyList()
        val data = line.removePrefix("data:").trim()
        if (data == "[DONE]") { done = true; pending.clear(); return emptyList() }
        // A whole JSON on its own line wins over a stray line held before it, which a
        // server that never sends blank lines would otherwise leave in the way forever.
        if (pending.isNotEmpty()) chunk(data)?.let { pending.clear(); return it }
        if (pending.isNotEmpty()) pending.append('\n')
        pending.append(data)
        val read = chunk(pending.toString()) ?: return emptyList()
        pending.clear()
        return read
    }

    /** One event's JSON, read; null while it is not whole yet. */
    private fun chunk(data: String): List<BackendEvent>? {
        if (data.isBlank()) return emptyList()
        val chunk = runCatching { OpenAiWire.json.parseToJsonElement(data).jsonObject }.getOrNull() ?: return null
        // `"error": null` beside a piece of the answer says that there is none (B407).
        chunk["error"]?.takeIf { it !is JsonNull }?.let { e ->
            error = ProviderTrouble.flat((e as? JsonObject)?.get("message")?.jsonPrimitive?.contentOrNull ?: e.toString())
            passing = ProviderTrouble.passing(e)
            noCredit = ProviderTrouble.noCredit(0, e)
            return emptyList()
        }
        (chunk["model"] as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotBlank() }?.let { served = it }
        (chunk["usage"] as? JsonObject)?.let { u ->
            soFar.usage = Usage(
                // OpenAI counts the cached tokens inside prompt_tokens; Anthropic apart. Kept apart here
                // (1.0.56), so input + cacheRead is what the model read on either wire.
                input = (u["prompt_tokens"]?.jsonPrimitive?.longOrNull ?: 0) -
                    ((u["prompt_tokens_details"] as? JsonObject)?.get("cached_tokens")?.jsonPrimitive?.longOrNull ?: 0),
                output = u["completion_tokens"]?.jsonPrimitive?.longOrNull ?: 0,
                cacheRead = (u["prompt_tokens_details"] as? JsonObject)?.get("cached_tokens")?.jsonPrimitive?.longOrNull ?: 0,
            )
        }
        val out = mutableListOf<BackendEvent>()
        (chunk["choices"] as? JsonArray)?.forEach { choiceEl ->
            val choice = choiceEl as? JsonObject ?: return@forEach
            (choice["finish_reason"] as? JsonPrimitive)?.contentOrNull?.let { finish = it; soFar.whole = true }
            val delta = (choice["delta"] ?: choice["message"]) as? JsonObject ?: return@forEach
            // A reasoning model's thinking, where the server sends it apart (DeepSeek, OpenRouter): shown, not said.
            ((delta["reasoning_content"] ?: delta["reasoning"]) as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotEmpty() }?.let {
                soFar.begun = true
                out += BackendEvent.ReasoningDelta(it)
                if (dialect == WireDialect.DEEPSEEK && delta["reasoning_content"] != null) reasoning.append(it)
            }
            // The provider's own keys on the message (Gemini), kept verbatim to send back to it.
            if (dialect == WireDialect.GEMINI) {
                val own = delta.filterKeys { it !in OpenAiWire.STANDARD_MESSAGE }
                if (own.isNotEmpty()) messageExtra = OpenAiWire.merge(messageExtra, JsonObject(own))
            }
            (delta["content"] as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotEmpty() }?.let {
                soFar.begun = true
                val (words, thought) = think.feed(it)
                if (thought.isNotEmpty()) out += BackendEvent.ReasoningDelta(thought)
                if (words.isNotEmpty()) {
                    text.append(words)
                    soFar.said = true
                    out += BackendEvent.TextDelta(words)
                }
            }
            (delta["tool_calls"] as? JsonArray)?.forEachIndexed { position, callEl ->
                val call = callEl as? JsonObject ?: return@forEachIndexed
                soFar.begun = true
                val index = call["index"]?.jsonPrimitive?.intOrNull ?: position
                val id = (call["id"] as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotBlank() }
                val name = ((call["function"] as? JsonObject)?.get("name") as? JsonPrimitive)?.contentOrNull.orEmpty()
                // Some servers give every call of an answer one index: another id with a name of its own is another call (B1176).
                val other = at[index]?.let { it.id != null && id != null && it.id != id && name.isNotBlank() } ?: true
                val slot = if (other) Call().also { calls += it; at[index] = it } else at.getValue(index)
                id?.let { slot.id = it }
                // Keys beyond the standard ones (Gemini's thought signature), merged across pieces, kept on this call.
                if (dialect == WireDialect.GEMINI) {
                    val own = call.filterKeys { it !in OpenAiWire.STANDARD_CALL }
                    if (own.isNotEmpty()) slot.extra = OpenAiWire.merge(slot.extra, JsonObject(own))
                }
                (call["function"] as? JsonObject)?.let { f ->
                    (f["name"] as? JsonPrimitive)?.contentOrNull?.let { slot.name += it }
                    when (val a = f["arguments"]) {
                        is JsonPrimitive -> a.contentOrNull?.let { slot.args.append(it) }
                        is JsonObject -> slot.args.append(a.toString())
                        else -> Unit
                    }
                }
            }
        }
        return out
    }

    /** The whole answer, once the stream has ended. */
    fun finish(at: Long = 0): BackendEvent {
        error?.let { e -> return passing?.let { BackendEvent.Failed(ProviderTrouble.worded("The provider answered $it", it, e), retryable = true) } ?: BackendEvent.Failed(ProviderTrouble.worded(e, 0, null, noCredit)) }
        think.flush().first.takeIf { it.isNotEmpty() }?.let { text.append(it) }
        // Neither a `[DONE]` nor a reason to have finished: the connection closed half way through the answer.
        val broke = !done && finish.isNullOrBlank()
        val refused = finish == "content_filter"
        val last = calls.lastOrNull()
        val given = HashSet<String>()
        val uses = calls.filter { it.name.isNotBlank() }.map { c ->
            // A call the cut may have reached before its arguments is not one without any.
            val input = parseArgs(c.args.toString(), cut = c === last && (broke || refused || finish == "length"))
            // One id for two calls answers neither for certain: the second is given one of its own (B1176).
            Part.ToolUse(c.id?.takeIf(given::add) ?: newId(), c.name, input, extra = c.extra, extraFrom = if (c.extra != null) dialect else "")
        }
        // Closed before a word of the answer: nothing to keep, and nothing said twice if it is asked again (B1173).
        if (broke && text.isBlank() && uses.isEmpty()) return soFar.brokeOff()
        if (refused && text.isBlank()) { text.clear(); text.append(ProviderTrouble.REFUSED) }
        val parts = buildList {
            if (text.isNotEmpty()) add(Part.Text(text.toString()))
            addAll(uses)
        }
        val stop = when {
            // What was refused is not run, though it asked for tools before (B1170).
            refused -> StopReason.REFUSAL
            uses.isNotEmpty() -> StopReason.TOOL_USE
            broke || finish == "length" -> StopReason.MAX_TOKENS
            else -> StopReason.END
        }
        val own = dialect == WireDialect.DEEPSEEK && reasoning.isNotEmpty() || dialect == WireDialect.GEMINI && messageExtra != null
        val turn = ChatTurn(
            Role.ASSISTANT, parts, at,
            wireFrom = if (own || uses.any { it.extra != null } || dialect == WireDialect.DEEPSEEK) dialect else "",
            reasoning = reasoning.toString().takeIf { dialect == WireDialect.DEEPSEEK && it.isNotEmpty() },
            extra = messageExtra,
        )
        return BackendEvent.Finished(stop, turn, soFar.usage, served = served)
    }

    private fun parseArgs(raw: String, cut: Boolean): JsonObject {
        if (raw.isBlank() && !cut) return JsonObject(emptyMap())
        return runCatching { OpenAiWire.json.parseToJsonElement(raw) as? JsonObject }.getOrNull()
            // A model that answered with its arguments cut short: the app says so rather than guess.
            ?: JsonObject(mapOf(BROKEN_ARGS to JsonPrimitive(raw.take(2000))))
    }

    companion object {
        /** The key a tool's input carries when its arguments did not arrive as JSON. */
        const val BROKEN_ARGS = "__unreadable_arguments"
        private var idCounter = 1L

        /** This launch's own mark: a conversation carried on after a restart never holds one name twice. */
        private val LAUNCH = Random.nextLong().toULong().toString(36)

        /** The name of a call that came without one. */
        internal fun callId(launch: String, n: Long): String = "call_${launch}_${n.toString(36)}"
    }
}

/** A backend for any OpenAI-compatible endpoint, over the app's Ktor client. */
class OpenAiChatBackend(
    private val http: HttpClient,
    private val endpoint: OpenAiEndpoint,
    private val now: () -> Long = { 0L },
) : ModelBackend {
    override val runsOwnLoop = false

    override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
        val body = OpenAiWire.body(request, endpoint).toString()
        val stream = OpenAiStream(dialect = endpoint.dialect)
        try {
            http.preparePost("${endpoint.baseUrl.trimEnd('/')}/chat/completions") {
                timeout {
                    // However long the answer is, as long as it goes on (B1174).
                    requestTimeoutMillis = LONGEST_MS
                    socketTimeoutMillis = STREAM_TIMEOUT_MS
                }
                endpoint.apiKey?.takeIf { it.isNotBlank() }?.let { header("Authorization", "Bearer $it") }
                endpoint.headers.forEach { (k, v) -> header(k, v) }
                header("Accept", "text/event-stream")
                setBody(TextContent(body, ContentType.Application.Json))
            }.execute { response ->
                if (!response.status.isSuccess()) {
                    val code = response.status.value
                    val body = response.bodyAsText()
                    ProviderTrouble.after(response.headers["Retry-After"])?.let { emit(BackendEvent.AsksToWait(it)) }
                    emit(BackendEvent.Failed(OpenAiWire.errorMessage(code, body), auth = ProviderTrouble.ofTheKey(code, ProviderTrouble.said(body)), retryable = ProviderTrouble.passes(code) && !ProviderTrouble.noCreditIn(code, body)))
                    return@execute
                }
                val channel = response.bodyAsChannel()
                while (!stream.done) {
                    val line = channel.readUTF8Line() ?: break
                    stream.line(line).forEach { emit(it) }
                }
                val end = stream.finish(now())
                if (end is BackendEvent.Failed) stream.soFar.lost()?.let { emit(it) }
                emit(end)
            }
        } catch (c: kotlinx.coroutines.CancellationException) {
            throw c
        } catch (t: Throwable) {
            stream.soFar.lost()?.let { emit(it) }
            emit(
                if (Unreachable.isNetwork(t) && stream.soFar.begun) stream.soFar.brokeOff()
                else if (Unreachable.isNetwork(t)) BackendEvent.Failed(Unreachable.say(endpoint.baseUrl, t.message ?: t::class.simpleName, t::class.simpleName), retryable = true)
                else BackendEvent.Failed(Unreachable.unreadable(Unreachable.host(endpoint.baseUrl), t)),
            )
        }
    }

    /** The models the endpoint offers, or the reason it would not say. */
    suspend fun models(): Result<List<String>> = runCatching {
        val response = http.get("${endpoint.baseUrl.trimEnd('/')}/models") {
            endpoint.apiKey?.takeIf { it.isNotBlank() }?.let { header("Authorization", "Bearer $it") }
            endpoint.headers.forEach { (k, v) -> header(k, v) }
        }
        val text = response.bodyAsText()
        if (!response.status.isSuccess()) throw NoList(response.status.value, OpenAiWire.errorMessage(response.status.value, text))
        OpenAiWire.modelIds(text)
    }

    companion object {
        /** A long answer streams for minutes; nothing arriving for this long is a dead connection. */
        const val STREAM_TIMEOUT_MS = 10 * 60 * 1000L

        /** The longest a whole answer may take: a slow model on the person's own computer writes a chapter for an hour. */
        const val LONGEST_MS = 6 * 60 * 60 * 1000L
    }
}

/**
 * Splits a model's words from its `<think>…</think>` reasoning as they stream (1.0.46):
 * local reasoning models write their thinking inline, and it was shown as the answer.
 * A tag may arrive cut across deltas ("<th", "ink>"), so a possible tag's first letters
 * are held back until the next delta says what they are.
 */
class ThinkSplitter {
    private var inside = false
    private val held = StringBuilder()

    /** The words and the reasoning in [delta], as far as they can be told apart yet. */
    fun feed(delta: String): Pair<String, String> {
        held.append(delta)
        val words = StringBuilder()
        val reasoning = StringBuilder()
        while (true) {
            val tag = if (inside) CLOSE else OPEN
            val at = held.indexOf(tag)
            if (at >= 0) {
                (if (inside) reasoning else words).append(held, 0, at)
                held.deleteRange(0, at + tag.length)
                inside = !inside
                continue
            }
            // Keep back only what could still become the tag.
            val keep = (1 until tag.length).lastOrNull { n -> held.length >= n && held.endsWith(tag.substring(0, n)) } ?: 0
            (if (inside) reasoning else words).append(held, 0, held.length - keep)
            held.deleteRange(0, held.length - keep)
            break
        }
        return words.toString() to reasoning.toString()
    }

    /** What is left at the end of the stream. */
    fun flush(): Pair<String, String> {
        val rest = held.toString()
        held.clear()
        return if (inside) "" to rest else rest to ""
    }

    private companion object {
        const val OPEN = "<think>"
        const val CLOSE = "</think>"
    }
}
