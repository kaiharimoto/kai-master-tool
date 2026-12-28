package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.wire.AnthropicModels
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import java.net.InetSocketAddress
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

/** An answer that another model takes over part-way, on both of Anthropic's wires, against a server of the test's own. */
class AnthropicTakeoverTest {
    private var answer = ""
    private val asked = mutableListOf<Pair<String, String>>()
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
        createContext("/") { x ->
            asked += x.requestHeaders["anthropic-beta"].orEmpty().joinToString(",") to x.requestBody.readBytes().decodeToString()
            x.responseHeaders.add("Content-Type", "text/event-stream")
            val body = answer.toByteArray()
            x.sendResponseHeaders(200, body.size.toLong())
            x.responseBody.use { it.write(body) }
        }
        start()
    }
    private val backend = AnthropicBackend("made-up", "http://127.0.0.1:${server.address.port}")

    @AfterTest
    fun close() {
        backend.close()
        server.stop(0)
    }

    private fun event(type: String, rest: String) = "event: $type\ndata: {\"type\":\"$type\"$rest}\n\n"

    private fun begun() = event("message_start", ""","message":{"id":"m","type":"message","role":"assistant","model":"made-up-1","content":[],"stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":1,"output_tokens":1}}""")

    private fun stream(stop: String, vararg blocks: Pair<String, String?>) = begun() + blocks.withIndex().joinToString("") { (i, b) ->
        event("content_block_start", ""","index":$i,"content_block":${b.first}""") +
            (b.second?.let { event("content_block_delta", ""","index":$i,"delta":$it""") } ?: "") + event("content_block_stop", ""","index":$i""")
    } + event("message_delta", ""","delta":{"stop_reason":"$stop","stop_sequence":null},"usage":{"output_tokens":2}""") + event("message_stop", "")

    private fun words(t: String) = """{"type":"text","text":""}""" to """{"type":"text_delta","text":"$t"}"""
    private fun call(id: String) = """{"type":"tool_use","id":"$id","name":"undo","input":{}}""" to """{"type":"input_json_delta","partial_json":"{}"}"""
    private val over = """{"type":"fallback","from":{"model":"made-up-1"},"to":{"model":"made-up-2"},"trigger":{"type":"refusal","category":null}}""" to null

    private fun request(advisor: String?, vararg history: ChatTurn, model: String = AnthropicModels.DEFAULT) =
        TurnRequest("system", history.toList(), AiTools.all.take(1), model = model, advisor = advisor)

    private fun said(request: TurnRequest) = runBlocking { backend.turn(request).toList() }

    @Test
    fun anAnswerAnotherModelTookOverIsKept() {
        for (advisor in listOf(null, "claude-opus-5-5")) {
            answer = stream("tool_use", words("Half"), call("t1"), over, words("whole."), call("t2"))
            val hi = ChatTurn.user("Hi")
            val done = assertIs<BackendEvent.Finished>(said(request(advisor, hi)).last(), "$advisor")
            val turn = done.turn!!
            assertEquals(StopReason.TOOL_USE, done.stop)
            assertEquals("made-up-2", done.served)
            assertEquals(listOf("Half", "whole."), turn.parts.filterIsInstance<Part.Text>().map { it.text })
            assertEquals(listOf("t2"), turn.toolUses.map { it.id }, "the call it took over from is not run")
            // Sent back as Anthropic asks: the block in its place, the call before it gone, and its beta even to a model that is not asked for it.
            answer = stream("end_turn", words("ok"))
            assertIs<BackendEvent.Finished>(said(request(advisor, hi, turn, ChatTurn.user("Go on"), model = "claude-haiku-4-5")).last())
            val (beta, body) = asked.last()
            assertTrue(AnthropicModels.FALLBACK_BETA in beta, beta)
            val back = backend.reader.readTree(body)["messages"][1]["content"]
            assertEquals(listOf("text", "fallback", "text", "tool_use"), back.map { it["type"].asText() })
            assertEquals(backend.reader.readTree("""{"type":"fallback","from":{"model":"made-up-1"},"to":{"model":"made-up-2"}}"""), back[1])
        }
    }

    @Test
    fun anAnswerIsNotLostForABlockTheLibraryDoesNotKnow() {
        answer = stream("end_turn", """{"type":"made_up_block","n":1}""" to null, words("Hello"))
        val done = assertIs<BackendEvent.Finished>(said(request(null, ChatTurn.user("Hi"))).last())
        assertEquals("Hello", done.turn!!.text)
        assertEquals("made-up-1", done.served)
        assertEquals(listOf("text"), backend.reader.readTree(done.turn!!.parts.filterIsInstance<Part.Opaque>().single().json).map { it["type"].asText() })
    }

    @Test
    fun theBetaGoesOnlyWhereItIsNeeded() {
        answer = stream("end_turn", words("ok"))
        said(request(null, ChatTurn.user("Hi"), model = "claude-haiku-4-5"))
        assertEquals("", asked.last().first)
        assertTrue("fallbacks" !in asked.last().second)
    }

    /** An error in the middle of an answer comes under the 200 it began with. */
    @Test
    fun anErrorInTheMiddleIsReadByItsKind() {
        fun failure(type: String, words: String, advisor: String?): BackendEvent.Failed {
            answer = begun() + event("error", ""","error":{"type":"$type","message":"$words"}""")
            return assertIs<BackendEvent.Failed>(said(request(advisor, ChatTurn.user("Hi"))).last())
        }
        for (advisor in listOf(null, "claude-opus-5-5")) {
            val busy = failure("overloaded_error", "Overloaded", advisor)
            assertTrue(busy.retryable && busy.message.startsWith("Anthropic answered 529: ") && "Overloaded" in busy.message && "200" !in busy.message, busy.message)
            assertTrue(failure("api_error", "Broken", advisor).retryable)
            val rate = failure("rate_limit_error", "Slow down", advisor)
            assertTrue(rate.retryable && rate.message.startsWith("Anthropic is rate-limiting"), rate.message)
            val key = failure("authentication_error", "No key", advisor)
            assertTrue(key.auth && !key.retryable && key.message.startsWith("Anthropic did not accept the key (401): "), key.message)
            val no = failure("invalid_request_error", "No", advisor)
            assertTrue(!no.retryable && !no.auth && no.message.startsWith("Anthropic answered 400: "), no.message)
        }
    }

    /** A refusal inside a call is taken over by nobody, and leaves its input cut short: nothing is run, and the words stay. */
    @Test
    fun aRefusalInsideACallKeepsTheAnswerAndRunsNothing() {
        for (advisor in listOf(null, "claude-opus-5-5")) {
            answer = stream("refusal", words("Half"), """{"type":"tool_use","id":"t1","name":"undo","input":{}}""" to """{"type":"input_json_delta","partial_json":"{\"a\": \"b"}""")
            val done = assertIs<BackendEvent.Finished>(said(request(advisor, ChatTurn.user("Hi"))).last(), "$advisor")
            assertEquals(StopReason.REFUSAL, done.stop)
            assertEquals("Half", done.turn!!.text)
        }
    }
}
