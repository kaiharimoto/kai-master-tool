package com.kaiharimoto.neue.ai

import com.anthropic.helpers.BetaMessageAccumulator
import com.anthropic.errors.AnthropicServiceException
import com.anthropic.models.beta.messages.BetaUsage
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.node.ArrayNode
import com.fasterxml.jackson.databind.node.JsonNodeFactory
import com.fasterxml.jackson.databind.node.ObjectNode
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.advisor.Advisor
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.wire.AnswerSoFar
import com.kaiharimoto.mastertool.core.ai.wire.ProviderTrouble
import com.kaiharimoto.mastertool.core.ai.wire.Unreachable
import com.kaiharimoto.mastertool.core.ai.wire.AnthropicModels
import com.kaiharimoto.mastertool.core.ai.wire.FallbackBlocks
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.job
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import com.anthropic.models.beta.messages.MessageCreateParams as BetaParams

/**
 * O.3b: a turn that offers Anthropic's advisor, on the SDK's beta messages with `advisor-tool-2026-03-01`. The request is
 * today's request exactly ([AnthropicBackend.params]) read as JSON, with the advisor tool added and every assistant turn's
 * content replayed as it came — its advisor blocks too, which only this wire sends back. The advisor's tokens are counted
 * at its own model's price ([Advisor.fold]).
 */
internal fun AnthropicBackend.advisorTurn(request: TurnRequest): Flow<BackendEvent> = flow {
    val model = request.model.ifBlank { AnthropicModels.DEFAULT }
    val advisor = request.advisor ?: error("no advisor")
    val params = advisorParams(request, model, advisor)
    val soFar = AnswerSoFar()
    try {
        val response = client.beta().messages().createStreaming(params)
        val handle = currentCoroutineContext().job.invokeOnCompletion { runCatching { response.close() } }
        val accumulator = BetaMessageAccumulator.create()
        var lastBlock = -1L
        var whole = false
        try {
            val events = response.stream().iterator()
            while (events.hasNext()) {
                val event = events.next()
                accumulator.accumulate(event)
                whole = whole || event.isMessageStop()
                soFar.begun = soFar.begun || event.isContentBlockStart()
                event.messageStart().ifPresent { runCatching { soFar.usage = usageOf(model, it.message().usage()) } }
                event.messageDelta().ifPresent { d -> runCatching { soFar.usage = soFar.usage?.copy(output = d.usage().outputTokens()); soFar.whole = true } }
                val delta = event.contentBlockDelta()
                val thought = delta.flatMap { it.delta().thinking() }.map { it.thinking() }.orElse("")
                if (thought.isNotEmpty()) emit(BackendEvent.ReasoningDelta(thought))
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
            val server = block.serverToolUse().orElse(null)
            if (server != null) {
                val use = server
                val name = use.name().asString()
                if (name == Advisor.NAME) {
                    emit(BackendEvent.ToolSeen(ADVISOR_LINE, ""))
                } else {
                    val input = runCatching { json.parseToJsonElement(text(use._input())) as? JsonObject }.getOrNull()
                    val what = (input?.get("query") ?: input?.get("url"))?.let { (it as? JsonPrimitive)?.content }
                    emit(BackendEvent.ToolSeen(name, if (what != null) "“$what”" else ""))
                }
            }
            // What another model took over from is not run.
            if (at > tookOver) block.toolUse().ifPresent { use ->
                val input = runCatching { json.parseToJsonElement(text(use._input())) as? JsonObject }.getOrNull()
                parts += Part.ToolUse(use.id(), use.name(), input ?: JsonObject(emptyMap()))
            }
        }
        // The whole content as it came, the advisor's blocks too (encrypted ones replayed as they are): this wire's own.
        parts += Part.Opaque(Advisor.PROVIDER, JsonArray(FallbackBlocks.sentBack(content.filter { it.isNotEmpty() })).toString())
        val reason = message.stopReason().map { it.asString() }.orElse("end_turn")
        if (reason == "model_context_window_exceeded" && parts.none { it is Part.Text || it is Part.ToolUse }) {
            emit(BackendEvent.Spent(usageOf(model, message.usage())))
            emit(BackendEvent.Failed("The conversation is over the model's context window."))
            return@flow
        }
        val stop = stopOf(reason)
        if (stop == StopReason.REFUSAL && parts.none { it is Part.Text }) parts.add(0, Part.Text(ProviderTrouble.REFUSED))
        emit(BackendEvent.Finished(stop, ChatTurn(Role.ASSISTANT, parts, now()), usageOf(model, message.usage()), served = FallbackBlocks.servedBy(content) ?: runCatching { message.model().asString() }.getOrDefault("")))
    } catch (c: kotlinx.coroutines.CancellationException) {
        throw c
    } catch (t: Throwable) {
        asksToWait(t)?.let { emit(it) }
        soFar.lost()?.let { emit(it) }
        emit(if (soFar.begun && t !is AnthropicServiceException && Unreachable.isNetwork(t)) soFar.brokeOff() else failed(t, model))
    }
}.flowOn(Dispatchers.IO)

/** The round's use: the executor's, with each advisor call's tokens folded in at the advisor's price. */
internal fun usageOf(model: String, u: BetaUsage): Usage {
    val own = Usage(u.inputTokens(), u.outputTokens(), u.cacheReadInputTokens().orElse(0L), u.cacheCreationInputTokens().orElse(0L))
    val advisors = u.iterations().orElse(emptyList()).filter { it.type().asString() == Advisor.ITERATION }.map {
        Advisor.Iteration(it.model().map { m -> m.asString() }.orElse(""), Usage(it.inputTokens(), it.outputTokens(), it.cacheReadInputTokens(), it.cacheCreationInputTokens()))
    }
    return Advisor.fold(Providers.anthropic.id, model, own, advisors)
}

/** Today's request ([AnthropicBackend.params]) as the beta's, with the advisor offered and every turn replayed whole. */
internal fun AnthropicBackend.advisorParams(request: TurnRequest, model: String, advisor: String): BetaParams {
    val plain = params(request, model)
    val body = reader.readTree(text(plain._body())) as ObjectNode
    body.set<JsonNode>("messages", advisorMessages(request.history))
    val tools = (body.get("tools") as? ArrayNode) ?: body.putArray("tools")
    tools.addObject().put("type", Advisor.TYPE).put("name", Advisor.NAME).put("model", advisor)
    val b = BetaParams.builder()
        .body(sdk(body.toString(), BetaParams.Body::class.java))
        // The body holds the plain request's own additions already: given again they are written twice (B630).
        .addBeta(Advisor.BETA)
    if (fallbackBeta(model, request.history)) b.addBeta(AnthropicModels.FALLBACK_BETA)
    return b.build()
}

/**
 * The history as the beta's messages, consecutive turns of one role merged: an assistant turn sent back exactly as it came
 * (this wire's opaque first, else the plain wire's), every other turn as the plain wire writes it.
 */
internal fun AnthropicBackend.advisorMessages(history: List<ChatTurn>): ArrayNode {
    val f = JsonNodeFactory.instance
    val out = f.arrayNode()
    var lastRole: Role? = null
    history.forEach { turn ->
        val whole = if (turn.role == Role.ASSISTANT) {
            val opaque = turn.parts.filterIsInstance<Part.Opaque>().let { o -> o.firstOrNull { it.provider == Advisor.PROVIDER } ?: o.firstOrNull { it.provider == AnthropicBackend.PROVIDER } }
            opaque?.let { runCatching { reader.readTree(it.json) as ArrayNode }.getOrNull() }
        } else {
            null
        }
        val blocks = whole?.toList() ?: blocks(turn).map { reader.readTree(text(it)) }
        if (blocks.isEmpty()) return@forEach
        if (lastRole == turn.role) {
            (out.last().get("content") as ArrayNode).addAll(blocks)
        } else {
            out.addObject().put("role", if (turn.role == Role.USER) "user" else "assistant").putArray("content").addAll(blocks)
            lastRole = turn.role
        }
    }
    return out
}

/** What the chat says when Ai consulted its advisor; the advice itself is the model's, often encrypted. */
internal const val ADVISOR_LINE = "Consulted its advisor"
