package com.kaiharimoto.neue.ai

import com.anthropic.client.AnthropicClient
import com.anthropic.core.Timeout
import com.anthropic.client.okhttp.AnthropicOkHttpClient
import com.anthropic.core.JsonValue
import com.anthropic.errors.AnthropicServiceException
import com.anthropic.helpers.MessageAccumulator
import com.anthropic.models.messages.CacheControlEphemeral
import com.anthropic.models.messages.ContentBlockParam
import com.anthropic.models.messages.MessageCreateParams
import com.anthropic.models.messages.MessageParam
import com.anthropic.models.messages.OutputConfig
import com.anthropic.models.messages.TextBlockParam
import com.anthropic.models.messages.ThinkingConfigAdaptive
import com.anthropic.models.messages.WebFetchTool20250910
import com.anthropic.models.messages.WebFetchTool20260209
import com.anthropic.models.messages.WebSearchTool20250305
import com.anthropic.models.messages.WebSearchTool20260209
import com.anthropic.models.messages.Tool
import com.anthropic.models.messages.ToolResultBlockParam
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.wire.AnswerSoFar
import com.kaiharimoto.mastertool.core.ai.wire.ProviderTrouble
import com.kaiharimoto.mastertool.core.ai.wire.AnthropicModels
import com.kaiharimoto.mastertool.core.ai.wire.FallbackBlocks
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiWire
import com.kaiharimoto.mastertool.core.ai.wire.Unreachable
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.job
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import java.time.Duration

/**
 * Claude through Anthropic's API, with the official Java SDK (`anthropic-java`),
 * on the desk and on the tablet alike.
 *
 * - **Streamed**, so text arrives as it is written and a long answer never times out;
 *   `MessageAccumulator` puts the final message together.
 * - **Cached**: the system prompt carries a cache breakpoint and the request asks for
 *   automatic caching of the conversation, which only grows at the end.
 * - **Replayed exactly**: each assistant turn keeps its content blocks — thinking
 *   blocks and their signatures included — as the SDK's own JSON ([Part.Opaque]), and
 *   is sent back byte for byte; the newest models refuse edited thinking.
 * - **Per model** ([AnthropicModels]): adaptive thinking and `effort` where the model
 *   takes them, and the server-side refusal fallback where Anthropic offers it.
 *
 * Tool inputs are not streamed eagerly: they are small, nothing draws them as they
 * arrive, and the accumulator parses each whole — the app checks every input
 * against its schema before it runs anyway (`ToolArgs.problem`).
 */
class AnthropicBackend(
    apiKey: String,
    baseUrl: String? = null,
    internal val now: () -> Long = { System.currentTimeMillis() },
) : ModelBackend {
    override val runsOwnLoop = false

    /** Where this connection asks: what is said not to answer when the network fails (B633). */
    private val address = baseUrl?.takeIf { it.isNotBlank() } ?: Providers.anthropic.baseUrl.orEmpty()

    internal val client: AnthropicClient = AnthropicOkHttpClient.builder()
        .apiKey(apiKey)
        .apply { if (!baseUrl.isNullOrBlank()) baseUrl(baseUrl) }
        // Nothing arriving for a quarter of an hour is a dead connection; an answer that goes on may take as long as it takes
        // (B1174: one figure is the library's limit on the whole of it).
        .timeout(Timeout.builder().connect(Duration.ofMinutes(1)).read(SILENCE).write(SILENCE).request(LONGEST).build())
        // One retry layer, the loop's (1.0.98, the red team): the SDK's two under the loop's two made nine requests a round.
        .maxRetries(0)
        .build()

    /** Only for reading JSON text into a tree; the SDK's own mapper turns trees into its types ([JsonValue.convert]). */
    internal val reader = com.fasterxml.jackson.databind.ObjectMapper()
    internal val json = Json { ignoreUnknownKeys = true }

    /** JSON text as an SDK type, through the SDK's own mapper. */
    internal fun <T : Any> sdk(text: String, type: Class<T>): T =
        JsonValue.fromJsonNode(reader.readTree(text)).convert(type) ?: error("Not a ${type.simpleName}: $text")

    /** An SDK value as JSON text. */
    internal fun text(value: Any): String = JsonValue.from(value).convert(com.fasterxml.jackson.databind.JsonNode::class.java)?.toString() ?: "null"

    /** O.3b: a request that offers Anthropic's advisor goes the beta way ([advisorTurn]); every other one as before. */
    override fun turn(request: TurnRequest): Flow<BackendEvent> = if (request.advisor != null) advisorTurn(request) else plainTurn(request)

    private fun plainTurn(request: TurnRequest): Flow<BackendEvent> = flow {
        val model = request.model.ifBlank { AnthropicModels.DEFAULT }
        val params = params(request, model)
        val soFar = AnswerSoFar()
        try {
            val response = client.messages().createStreaming(params)
            // Stop pressed: closing the stream is what ends the blocking read below.
            val handle = currentCoroutineContext().job.invokeOnCompletion { runCatching { response.close() } }
            val accumulator = MessageAccumulator.create()
            var lastBlock = -1L
            var whole = false
            try {
                val events = response.stream().iterator()
                // Text blocks are paragraphs of their own once committed (ChatTurn.text), so
                // they are while streaming too, or the words jump when the turn lands (1.0.46).
                val thought = StringBuilder()
                while (events.hasNext()) {
                    val event = events.next()
                    accumulator.accumulate(event)
                    whole = whole || event.isMessageStop()
                    soFar.begun = soFar.begun || event.isContentBlockStart()
                    event.messageStart().ifPresent { runCatching { soFar.usage = usageOf(it.message().usage()) } }
                    event.messageDelta().ifPresent { d -> runCatching { soFar.usage = soFar.usage?.copy(output = d.usage().outputTokens()); soFar.whole = true } }
                    val delta = event.contentBlockDelta()
                    // Its thinking, summarised, as it thinks (1.0.47): for the person to follow along.
                    delta.flatMap { it.delta().thinking() }.ifPresent { t -> t.thinking().takeIf { it.isNotEmpty() }?.let { thought.append(it) } }
                    if (thought.isNotEmpty()) {
                        emit(BackendEvent.ReasoningDelta(thought.toString()))
                        thought.clear()
                    }
                    val words = delta.flatMap { it.delta().text() }
                    if (words.isPresent) {
                        val block = delta.get().index()
                        if (lastBlock >= 0 && block != lastBlock) emit(BackendEvent.TextDelta("\n\n"))
                        lastBlock = block
                        soFar.said = true
                        emit(BackendEvent.TextDelta(words.get().text()))
                    }
                }
            } finally {
                handle.dispose()
                runCatching { response.close() }
            }
            if (!whole) {
                soFar.lost()?.let { emit(it) }
                emit(soFar.brokeOff())
                return@flow
            }
            val message = accumulator.message()
            val parts = mutableListOf<Part>()
            val content = message.content().map { b -> goingBack(b) { b.toParam() } }
            val tookOver = FallbackBlocks.last(content)
            message.content().forEachIndexed { at, block ->
                block.text().ifPresent { parts += Part.Text(it.text()) }
                // Its own web search or fetch, run on Anthropic's side: a line in the chat (1.0.47).
                if (block.serverToolUse().isPresent) {
                    val use = block.serverToolUse().get()
                    val input = runCatching { json.parseToJsonElement(text(use._input())) as? JsonObject }.getOrNull()
                    val what = input?.get("query")?.let { (it as? kotlinx.serialization.json.JsonPrimitive)?.content }
                        ?: input?.get("url")?.let { (it as? kotlinx.serialization.json.JsonPrimitive)?.content }
                    emit(BackendEvent.ToolSeen(use.name().asString(), if (what != null) "“$what”" else ""))
                }
                // What another model took over from is not run.
                if (at > tookOver) block.toolUse().ifPresent { use ->
                    val input = runCatching { json.parseToJsonElement(text(use._input())) as? JsonObject }.getOrNull()
                    parts += Part.ToolUse(use.id(), use.name(), input ?: JsonObject(emptyMap()))
                }
            }
            // The whole content, thinking and all, exactly as it came: what the next request sends back.
            parts += Part.Opaque(PROVIDER, JsonArray(FallbackBlocks.sentBack(content.filter { it.isNotEmpty() })).toString())
            val reason = message.stopReason().map { it.asString() }.orElse("end_turn")
            if (reason == "model_context_window_exceeded" && parts.none { it is Part.Text || it is Part.ToolUse }) {
                emit(BackendEvent.Spent(usageOf(message.usage())))
                emit(BackendEvent.Failed("The conversation is over the model's context window."))
                return@flow
            }
            val stop = stopOf(reason)
            if (stop == StopReason.REFUSAL && parts.none { it is Part.Text }) {
                parts.add(0, Part.Text(ProviderTrouble.REFUSED))
            }
            emit(
                BackendEvent.Finished(
                    stop,
                    ChatTurn(Role.ASSISTANT, parts, now()),
                    usageOf(message.usage()),
                    // The model Anthropic says answered (2026-12), never the setting.
                    served = FallbackBlocks.servedBy(content) ?: runCatching { message.model().asString() }.getOrDefault(""),
                ),
            )
        } catch (c: kotlinx.coroutines.CancellationException) {
            throw c
        } catch (t: Throwable) {
            asksToWait(t)?.let { emit(it) }
            soFar.lost()?.let { emit(it) }
            emit(if (soFar.begun && t !is AnthropicServiceException && Unreachable.isNetwork(t)) soFar.brokeOff() else failed(t, model))
        }
    }.flowOn(Dispatchers.IO)

    private fun usageOf(u: com.anthropic.models.messages.Usage) = Usage(u.inputTokens(), u.outputTokens(), u.cacheReadInputTokens().orElse(0L), u.cacheCreationInputTokens().orElse(0L))

    /** For how long the provider asks to be left alone, where it says (B1175). */
    internal fun asksToWait(t: Throwable): BackendEvent.AsksToWait? =
        ProviderTrouble.after((t as? AnthropicServiceException)?.headers()?.values("retry-after")?.firstOrNull())?.let(BackendEvent::AsksToWait)

    /**
     * One of an answer's blocks as the next request sends it back ([param]). The library has no name for a `fallback` block on
     * this wire, and would lose the whole answer for it; any other it does not know is let go of: an empty one.
     */
    internal fun goingBack(block: Any, param: () -> Any): JsonObject {
        fun read(value: Any) = json.parseToJsonElement(text(value)) as? JsonObject
        val sent = runCatching { read(param()) }.getOrElse { read(block)?.takeIf { FallbackBlocks.last(listOf(it)) == 0 } } ?: return JsonObject(emptyMap())
        return if (FallbackBlocks.last(listOf(sent)) == 0) FallbackBlocks.plain(sent) else sent
    }

    /** Whether the request goes under the beta of another model taking over: it asks for it, or sends back a turn where one did. */
    internal fun fallbackBeta(model: String, history: List<ChatTurn>): Boolean =
        AnthropicModels.fallbacks(model) || history.any { t -> t.parts.any { it is Part.Opaque && FallbackBlocks.holds(it.json) } }

    /** A failed request in words, and whether to try again. */
    internal fun failed(t: Throwable, model: String): BackendEvent.Failed = when (t) {
        is AnthropicServiceException -> {
            val status = AnthropicModels.status(t.statusCode(), t.errorType().map { it.asString() }.orElse(null))
            // Its words, and not the whole of what it sent (B1171).
            val said = ProviderTrouble.said(runCatching { reader.readTree(text(t.body())).let { if (it.isTextual) it.textValue() else if (it.isNull) "" else it.toString() } }.getOrDefault(""))
            when (status) {
                401 -> BackendEvent.Failed(ProviderTrouble.worded("Anthropic did not accept the key ($status)", status, said), auth = true)
                403 -> BackendEvent.Failed(ProviderTrouble.worded("The key cannot use $model ($status)", status, said), auth = true)
                429 -> BackendEvent.Failed("Anthropic is rate-limiting this key; try again in a moment.", retryable = true)
                else -> BackendEvent.Failed(ProviderTrouble.worded("Anthropic answered $status", status, said), retryable = status >= 500)
            }
        }
        // The library's own words say only that a request failed: what it was is under them.
        else -> if (Unreachable.isNetwork(t)) generateSequence(t) { it.cause }.take(6).last().let { BackendEvent.Failed(Unreachable.say(address, it.message ?: it::class.simpleName, it::class.simpleName), retryable = true) }
        else BackendEvent.Failed(Unreachable.unreadable("Anthropic", t))
    }

    /** Why a turn stopped, from the API's word. */
    internal fun stopOf(reason: String): StopReason = when (reason) {
        "tool_use" -> StopReason.TOOL_USE
        "pause_turn" -> StopReason.PAUSED
        "max_tokens", "model_context_window_exceeded" -> StopReason.MAX_TOKENS
        "refusal" -> StopReason.REFUSAL
        else -> StopReason.END
    }

    internal fun params(request: TurnRequest, model: String): MessageCreateParams {
        val b = MessageCreateParams.builder()
            .model(model)
            .maxTokens(AnthropicModels.maxTokens(model))
            .systemOfTextBlockParams(
                listOf(TextBlockParam.builder().text(request.system).cacheControl(CacheControlEphemeral.builder().build()).build()),
            )
            .messages(messages(request.history))
            // Automatic caching of the conversation: it only ever grows at the end.
            .cacheControl(CacheControlEphemeral.builder().build())
        // web_search and web_fetch are Anthropic's own tools, run on its side, when the model has them (1.0.47) — only when
        // the person lets Ai reach outside without asking (the red team, 2026-10): those calls never pass the app, so under
        // Ask they go as the app's own tools, which AiHost asks about.
        request.tools.forEach { spec ->
            when {
                request.serverWeb && spec.name == "web_search" -> if (AnthropicModels.adaptive(model)) {
                    b.addTool(WebSearchTool20260209.builder().maxUses(5).build())
                } else {
                    b.addTool(WebSearchTool20250305.builder().maxUses(5).build())
                }
                request.serverWeb && spec.name == "web_fetch" -> if (AnthropicModels.adaptive(model)) {
                    b.addTool(WebFetchTool20260209.builder().maxUses(5).build())
                } else {
                    b.addTool(WebFetchTool20250910.builder().maxUses(5).build())
                }
                else -> b.addTool(tool(spec))
            }
        }
        if (AnthropicModels.adaptive(model)) {
            // Summarised thinking, streamed: the person can read how it got there (1.0.47).
            b.thinking(ThinkingConfigAdaptive.builder().display(ThinkingConfigAdaptive.Display.SUMMARIZED).build())
        }
        AnthropicModels.effort(model, request.effort)?.let { b.outputConfig(OutputConfig.builder().effort(OutputConfig.Effort.of(it)).build()) }
        if (fallbackBeta(model, request.history)) b.putAdditionalHeader("anthropic-beta", AnthropicModels.FALLBACK_BETA)
        if (AnthropicModels.fallbacks(model)) {
            b.putAdditionalBodyProperty("fallbacks", JsonValue.from("default"))
        }
        return b.build()
    }

    private fun tool(spec: ToolSpec): Tool = Tool.builder()
        .name(spec.name)
        .description(spec.description)
        .inputSchema(sdk(spec.schema.toString(), Tool.InputSchema::class.java))
        .build()

    /** The history as Anthropic messages; consecutive turns of one role are merged, as the API wants them alternating. */
    internal fun messages(history: List<ChatTurn>): List<MessageParam> {
        val out = mutableListOf<Pair<Role, MutableList<ContentBlockParam>>>()
        history.forEach { turn ->
            val blocks = blocks(turn)
            if (blocks.isEmpty()) return@forEach
            if (out.lastOrNull()?.first == turn.role) out.last().second += blocks else out += turn.role to blocks.toMutableList()
        }
        return out.map { (role, blocks) ->
            MessageParam.builder()
                .role(if (role == Role.USER) MessageParam.Role.USER else MessageParam.Role.ASSISTANT)
                .contentOfBlockParams(blocks)
                .build()
        }
    }

    internal fun blocks(turn: ChatTurn): List<ContentBlockParam> {
        if (turn.role == Role.ASSISTANT) {
            turn.parts.filterIsInstance<Part.Opaque>().firstOrNull { it.provider == PROVIDER }?.let { opaque ->
                runCatching {
                    val node = reader.readTree(opaque.json)
                    return node.map { JsonValue.fromJsonNode(it).convert(ContentBlockParam::class.java)!! }
                }
            }
        }
        return turn.parts.mapNotNull { part ->
            when (part) {
                is Part.Text -> part.text.takeIf { it.isNotBlank() }?.let { ContentBlockParam.ofText(TextBlockParam.builder().text(it).build()) }
                is Part.Context -> ContentBlockParam.ofText(TextBlockParam.builder().text(OpenAiWire.contextBlock(part.text)).build())
                is Part.ToolUse -> ContentBlockParam.ofToolUse(
                    com.anthropic.models.messages.ToolUseBlockParam.builder()
                        .id(part.id)
                        .name(part.name)
                        .input(sdk(part.input.toString(), com.anthropic.models.messages.ToolUseBlockParam.Input::class.java))
                        .build(),
                )
                is Part.ToolResult -> ContentBlockParam.ofToolResult(
                    ToolResultBlockParam.builder().toolUseId(part.id).content(part.sent).isError(part.isError).build(),
                )
                is Part.Image -> part.data?.let { data ->
                    ContentBlockParam.ofImage(
                        com.anthropic.models.messages.ImageBlockParam.builder()
                            .source(
                                com.anthropic.models.messages.Base64ImageSource.builder()
                                    .data(data)
                                    .mediaType(com.anthropic.models.messages.Base64ImageSource.MediaType.of(part.mime))
                                    .build(),
                            )
                            .build(),
                    )
                } ?: ContentBlockParam.ofText(TextBlockParam.builder().text(part.missing).build())
                is Part.Opaque, is Part.Activity, is Part.Reasoning -> null
            }
        }
    }

    /** The models this key can use, newest first as Anthropic lists them. */
    suspend fun models(): Result<List<String>> = kotlinx.coroutines.withContext(Dispatchers.IO) {
        runCatching { client.models().list().autoPager().map { it.id() }.toList() }
    }

    fun close() = runCatching { client.close() }

    companion object {
        const val PROVIDER = "anthropic"
        internal val SILENCE: Duration = Duration.ofMinutes(15)
        internal val LONGEST: Duration = Duration.ofHours(6)
    }
}
