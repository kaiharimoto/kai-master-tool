package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.wire.OpenAiChatBackend
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiEndpoint
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiWire
import com.kaiharimoto.mastertool.core.ai.wire.WireDialect
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The provider mix's wires (2026-12): an agent's second tool round on DeepSeek, Gemini and Grok, scripted, the second
 * request's body read as each provider asks for it. What a real API says is `ProviderLiveTest`'s, behind keys.
 */
class ProviderWireTest {
    private val tool = ToolSpec("search_cards", "Find cards.", Json.parseToJsonElement("""{"type":"object","properties":{"query":{"type":"string"}}}""").jsonObject, ToolGroup.entries.first())

    private fun sse(vararg chunks: String) = chunks.joinToString("") { "data: $it\n\n" } + "data: [DONE]\n\n"

    /** Two rounds through the real backend and loop: a tool call, then an answer. The bodies sent, in order. */
    private suspend fun twoRounds(base: String, first: String, second: String = sse("""{"choices":[{"delta":{"content":"Done."},"finish_reason":"stop"}]}""")): List<JsonObject> {
        val bodies = ArrayList<JsonObject>()
        val engine = MockEngine { request ->
            bodies += Json.parseToJsonElement(request.body.toByteArray().decodeToString()).jsonObject
            respond(if (bodies.size == 1) first else second, HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "text/event-stream"))
        }
        val backend = OpenAiChatBackend(HttpClientFactory.create(engine), OpenAiEndpoint(base, apiKey = "k"))
        val loop = AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "Ash Blossom & Joyous Spring") })
        loop.run(TurnRequest("sys", listOf(ChatTurn.user("Find Ash.")), listOf(tool), model = "m")).toList()
        return bodies
    }

    private fun assistant(body: JsonObject) = body["messages"]!!.jsonArray.map { it.jsonObject }.single { it["role"]?.jsonPrimitive?.content == "assistant" }

    @Test
    fun deepSeeksReasoningGoesBackOnTheSecondRound() = runTest {
        val bodies = twoRounds(
            "https://api.deepseek.com",
            sse(
                """{"choices":[{"delta":{"reasoning_content":"They want Ash; "}}]}""",
                """{"choices":[{"delta":{"reasoning_content":"search it."}}]}""",
                """{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","type":"function","function":{"name":"search_cards","arguments":"{\"query\":\"Ash\"}"}}]},"finish_reason":"tool_calls"}]}""",
            ),
        )
        assertEquals(2, bodies.size)
        assertTrue(bodies[0]["messages"]!!.jsonArray.none { it.jsonObject["role"]?.jsonPrimitive?.content == "assistant" })
        val a = assistant(bodies[1])
        assertEquals("They want Ash; search it.", a["reasoning_content"]?.jsonPrimitive?.content)
        assertEquals("c1", a["tool_calls"]!!.jsonArray.single().jsonObject["id"]?.jsonPrimitive?.content)
    }

    @Test
    fun deepSeekIsSentAnEmptyReasoningForATurnItDidNotWrite() {
        val other = ChatTurn(Role.ASSISTANT, listOf(Part.Text("From another provider.")))
        val msgs = OpenAiWire.messages("s", listOf(ChatTurn.user("x"), other), WireDialect.DEEPSEEK, tools = true)
        assertEquals("", msgs.last().jsonObject["reasoning_content"]?.jsonPrimitive?.content)
        // Without tools it is never sent, as the docs say it is not needed then.
        assertNull(OpenAiWire.messages("s", listOf(ChatTurn.user("x"), other), WireDialect.DEEPSEEK, tools = false).last().jsonObject["reasoning_content"])
        // And DeepSeek's reasoning never goes to another provider.
        val mine = other.copy(wireFrom = WireDialect.DEEPSEEK, reasoning = "secret thoughts")
        assertTrue("secret thoughts" !in OpenAiWire.messages("s", listOf(ChatTurn.user("x"), mine), "", tools = true).toString())
        assertTrue("secret thoughts" !in OpenAiWire.messages("s", listOf(ChatTurn.user("x"), mine), WireDialect.GEMINI, tools = true).toString())
    }

    @Test
    fun geminisOwnKeysOnACallGoBackVerbatimOnThatCall() = runTest {
        // Whatever key Gemini puts on a call beyond the standard ones (the path is not hard-coded), merged across pieces.
        val bodies = twoRounds(
            "https://generativelanguage.googleapis.com/v1beta/openai",
            sse(
                """{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","type":"function","function":{"name":"search_cards","arguments":""},"extra_content":{"google":{"thought_signature":"SIG-A"}}}]}}]}""",
                """{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"{\"query\":\"Ash\"}"},"extra_content":{"google":{"more":1}}}]},"finish_reason":"tool_calls"}]}""",
            ),
        )
        val call = assistant(bodies[1])["tool_calls"]!!.jsonArray.single().jsonObject
        assertEquals("SIG-A", call["extra_content"]!!.jsonObject["google"]!!.jsonObject["thought_signature"]?.jsonPrimitive?.content)
        assertEquals("1", call["extra_content"]!!.jsonObject["google"]!!.jsonObject["more"]?.jsonPrimitive?.content)
        assertEquals("{\"query\":\"Ash\"}", call["function"]!!.jsonObject["arguments"]?.jsonPrimitive?.content)
    }

    @Test
    fun geminisKeysNeverGoToAnotherProvider() {
        val call = Part.ToolUse("c1", "search_cards", JsonObject(emptyMap()), extra = JsonObject(mapOf("extra_content" to JsonPrimitive("SIG"))), extraFrom = WireDialect.GEMINI)
        val turn = ChatTurn(Role.ASSISTANT, listOf(call), wireFrom = WireDialect.GEMINI)
        assertTrue("SIG" in OpenAiWire.messages("s", listOf(ChatTurn.user("x"), turn), WireDialect.GEMINI, tools = true).toString())
        assertTrue("SIG" !in OpenAiWire.messages("s", listOf(ChatTurn.user("x"), turn), WireDialect.DEEPSEEK, tools = true).toString())
        assertTrue("SIG" !in OpenAiWire.messages("s", listOf(ChatTurn.user("x"), turn), "", tools = true).toString())
    }

    @Test
    fun grokIsNeverSentWhatItsReasoningModelsRefuse() = runTest {
        val bodies = twoRounds(
            "https://api.x.ai/v1",
            sse(
                """{"choices":[{"delta":{"reasoning_content":"thinking"}}]}""",
                """{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","type":"function","function":{"name":"search_cards","arguments":"{}"}}]},"finish_reason":"tool_calls"}]}""",
            ),
        )
        bodies.forEach { b ->
            listOf("presence_penalty", "frequency_penalty", "stop", "reasoning_effort").forEach { k -> assertNull(b[k], "$k is never sent to Grok") }
        }
        // Grok's reasoning is not sent back: it answers without it.
        assertNull(assistant(bodies[1])["reasoning_content"])
    }

    @Test
    fun dialectsAreReadFromTheHostAlone() {
        assertEquals(WireDialect.DEEPSEEK, WireDialect.of("https://api.deepseek.com"))
        assertEquals(WireDialect.DEEPSEEK, WireDialect.of("https://api.deepseek.com/v1"))
        assertEquals(WireDialect.GEMINI, WireDialect.of("https://generativelanguage.googleapis.com/v1beta/openai"))
        assertEquals(WireDialect.XAI, WireDialect.of("https://api.x.ai/v1"))
        assertEquals("", WireDialect.of("https://openrouter.ai/api/v1"))
        assertEquals("", WireDialect.of("https://deepseek.com.evil.example/v1"))
    }

    @Test
    fun aStoredTurnKeepsWhatGoesBack() {
        val turn = ChatTurn(
            Role.ASSISTANT,
            listOf(Part.ToolUse("c1", "x", JsonObject(emptyMap()), extra = JsonObject(mapOf("k" to JsonPrimitive("v"))), extraFrom = WireDialect.GEMINI)),
            wireFrom = WireDialect.DEEPSEEK, reasoning = "r",
        )
        val back = Json.decodeFromString(ChatTurn.serializer(), Json.encodeToString(ChatTurn.serializer(), turn))
        assertEquals(turn, back)
    }
}
