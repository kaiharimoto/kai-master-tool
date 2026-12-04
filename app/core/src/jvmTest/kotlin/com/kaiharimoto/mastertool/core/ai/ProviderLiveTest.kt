package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.wire.OpenAiChatBackend
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiEndpoint
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.http.HttpStatusCode
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * A real two-round tool call on each provider of the mix (2026-12), only when its switch and key are set, so CI never leans
 * on the network or a key. `NEUE_LIVE_DEEPSEEK` / `NEUE_LIVE_GEMINI` / `NEUE_LIVE_XAI` name the model ("1" for the default
 * below); `NEUE_DEEPSEEK_KEY` / `NEUE_GEMINI_KEY` / `NEUE_XAI_KEY` hold the key. A pass means the second round — the one
 * that carries DeepSeek's reasoning and Gemini's signatures back — was accepted.
 */
class ProviderLiveTest {
    private val tool = ToolSpec(
        "search_cards", "Find a Yu-Gi-Oh! card by name. Always call it before answering.",
        Json.parseToJsonElement("""{"type":"object","properties":{"query":{"type":"string"}},"required":["query"]}""").jsonObject,
        ToolGroup.entries.first(),
    )

    private fun live(switch: String, keyVar: String, base: String, default: String) = runBlocking {
        val model = System.getenv(switch)?.takeIf { it.isNotBlank() }?.let { if (it == "1") default else it } ?: return@runBlocking
        val key = System.getenv(keyVar)?.takeIf { it.isNotBlank() } ?: return@runBlocking
        // Core names no engine of its own: Java's client answers for it here, the whole stream read at once.
        val web = java.net.http.HttpClient.newHttpClient()
        val engine = MockEngine { request ->
            val asked = java.net.http.HttpRequest.newBuilder(java.net.URI(request.url.toString()))
                .header("Authorization", request.headers["Authorization"].orEmpty())
                .header("Content-Type", "application/json")
                .POST(java.net.http.HttpRequest.BodyPublishers.ofString(request.body.toByteArray().decodeToString())).build()
            val got = web.send(asked, java.net.http.HttpResponse.BodyHandlers.ofString())
            respond(got.body(), HttpStatusCode.fromValue(got.statusCode()))
        }
        val backend = OpenAiChatBackend(HttpClientFactory.create(engine), OpenAiEndpoint(base, apiKey = key))
        var calls = 0
        val events = AgentLoop(backend, { c -> calls++; Part.ToolResult(c.id, c.name, "Ash Blossom & Joyous Spring: a hand trap.") }, maxSteps = 3)
            .run(TurnRequest("Use the tool, then answer in one line.", listOf(ChatTurn.user("Look up Ash Blossom, then tell me what it is.")), listOf(tool), model = model))
            .toList()
        events.filterIsInstance<AgentEvent.Failed>().firstOrNull()?.let { fail("$base refused a round: ${it.message}") }
        assertTrue(calls >= 1, "the model called the tool")
        assertTrue(events.filterIsInstance<AgentEvent.Done>().isNotEmpty(), "the second round was answered")
    }

    @Test
    fun deepSeek() = live("NEUE_LIVE_DEEPSEEK", "NEUE_DEEPSEEK_KEY", "https://api.deepseek.com", "deepseek-flash")

    @Test
    fun gemini() = live("NEUE_LIVE_GEMINI", "NEUE_GEMINI_KEY", "https://generativelanguage.googleapis.com/v1beta/openai", "gemini-3-flash")

    @Test
    fun grok() = live("NEUE_LIVE_XAI", "NEUE_XAI_KEY", "https://api.x.ai/v1", "grok-4.7")
}
