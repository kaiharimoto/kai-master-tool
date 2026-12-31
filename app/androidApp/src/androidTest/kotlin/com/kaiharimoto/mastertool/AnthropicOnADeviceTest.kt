package com.kaiharimoto.mastertool

import androidx.test.ext.junit.runners.AndroidJUnit4
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.neue.ai.AnthropicBackend
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.net.InetAddress
import java.net.ServerSocket
import kotlin.concurrent.thread

/**
 * Anthropic's own library as the APK carries it, with Jackson under it: a question written and an answer read on Android itself,
 * from a server of the test's own. On a desk many tests ask it, and on a device none did.
 */
@RunWith(AndroidJUnit4::class)
class AnthropicOnADeviceTest {
    private fun event(type: String, rest: String) = "event: $type\ndata: {\"type\":\"$type\"$rest}\n\n"

    private val answer = event("message_start", ""","message":{"id":"m","type":"message","role":"assistant","model":"made-up-1","content":[],"stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":1,"output_tokens":1}}""") +
        event("content_block_start", ""","index":0,"content_block":{"type":"text","text":""}""") +
        event("content_block_delta", ""","index":0,"delta":{"type":"text_delta","text":"Half é whole."}""") +
        event("content_block_stop", ""","index":0""") +
        event("content_block_start", ""","index":1,"content_block":{"type":"tool_use","id":"t1","name":"undo","input":{}}""") +
        event("content_block_delta", ""","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"steps\":2}"}""") +
        event("content_block_stop", ""","index":1""") +
        event("message_delta", ""","delta":{"stop_reason":"tool_use","stop_sequence":null},"usage":{"output_tokens":2}""") + event("message_stop", "")

    /** One request answered with [answer]; what was asked is kept in [asked]. */
    private var asked = ""

    private fun serve(socket: ServerSocket) = thread(isDaemon = true, name = "made-up-anthropic") {
        socket.accept().use { line ->
            val from = line.getInputStream()
            val head = StringBuilder()
            while (!head.endsWith("\r\n\r\n")) head.append(from.read().also { check(it >= 0) { "the question broke off" } }.toChar())
            val length = Regex("(?i)content-length: (\\d+)").find(head)?.groupValues?.get(1)?.toInt() ?: 0
            val body = ByteArray(length)
            var had = 0
            while (had < length) had += from.read(body, had, length - had).also { check(it > 0) { "the question broke off" } }
            asked = head.toString() + body.decodeToString()
            val words = answer.toByteArray()
            line.getOutputStream().apply {
                write("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: ${words.size}\r\nConnection: close\r\n\r\n".toByteArray())
                write(words)
                flush()
            }
        }
    }

    @Test(timeout = 120_000)
    fun anAnswerIsReadOnAndroid() {
        ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")).use { socket ->
            val served = serve(socket)
            val backend = AnthropicBackend("made-up", "http://127.0.0.1:${socket.localPort}")
            try {
                val said = runBlocking { backend.turn(TurnRequest("system", listOf(ChatTurn.user("Hi é")), AiTools.all.take(1), model = "made-up-1")).toList() }
                served.join(10_000)
                val done = said.last() as? BackendEvent.Finished ?: throw AssertionError("it did not end: $said")
                assertEquals(StopReason.TOOL_USE, done.stop)
                assertEquals("made-up-1", done.served)
                assertEquals("Half é whole.", done.turn!!.parts.filterIsInstance<Part.Text>().joinToString("") { it.text })
                assertEquals("undo {\"steps\":2}", done.turn!!.toolUses.joinToString { "${it.name} ${it.input}" })
                assertTrue("what was asked: $asked", asked.startsWith("POST /v1/messages") && "Hi é" in asked && AiTools.all.first().name in asked)
            } finally {
                backend.close()
            }
        }
    }
}
