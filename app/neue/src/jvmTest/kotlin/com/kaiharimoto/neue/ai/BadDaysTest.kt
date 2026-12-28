package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiChatBackend
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiEndpoint
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.cancel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread
import kotlin.math.roundToInt
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * A provider's bad days (`fixtures/ai/bad-days.json`, written by `tools/rewrite/bad-days.py`), a message sent on each and another
 * after it, over a real connection. What came of each is held to `bad-days-told.json`, which Rust's `bad_days_tests` answers
 * too; `NEUE_BAD_DAYS_WRITE=1` writes it anew.
 */
class BadDaysTest {
    @Serializable
    data class Reply(val says: String, val short: Int, val hangs: Boolean)

    @Serializable
    data class Day(val name: String, val wire: String, val stop: Boolean, val replies: List<Reply>)

    @Serializable
    data class Told(
        val day: String,
        /** How many requests the first message came to, and how long each after the first waited, in whole seconds. */
        val requests: Int,
        val waits: List<Int>,
        val problem: String?,
        val auth: Boolean,
        val notice: String?,
        /** The box, and what waits in the queue. */
        val box: String,
        val turns: List<String>,
        /** What Ai's notes hold afterwards. */
        val notes: List<String>,
        /** What it came to in the conversation's usage. */
        val used: String,
        /** Why a strict provider would refuse the next message, and what came of that. */
        val refused: String?,
        val next: String,
    )

    /** Answers each request with the next of [replies], and every one after them well. */
    private class Provider(private val anthropic: Boolean, private val replies: List<Reply>) : AutoCloseable {
        val door = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
        val at = "http://127.0.0.1:${door.localPort}" + if (anthropic) "" else "/v1"
        val asked = CopyOnWriteArrayList<Pair<Long, String>>()
        private val open = CopyOnWriteArrayList<Socket>()

        init {
            thread(isDaemon = true) { while (true) { val who = runCatching { door.accept() }.getOrNull() ?: break; thread(isDaemon = true) { runCatching { answers(who) } } } }
        }

        private fun answers(who: Socket) {
            val from = who.getInputStream()
            val head = StringBuilder()
            while (!head.endsWith("\r\n\r\n")) { val c = from.read(); if (c < 0) return; head.append(c.toChar()) }
            val long = Regex("content-length: *(\\d+)", RegexOption.IGNORE_CASE).find(head)?.groupValues?.get(1)?.toInt() ?: 0
            val body = String(from.readNBytes(long), Charsets.UTF_8)
            val reply = synchronized(asked) { asked += System.currentTimeMillis() to body; replies.getOrNull(asked.size - 1) } ?: Reply(well(anthropic), 0, false)
            val bytes = reply.says.toByteArray()
            who.getOutputStream().run { write(bytes, 0, bytes.size - reply.short); flush() }
            if (reply.hangs) open += who else { who.shutdownOutput(); who.close() }
        }

        override fun close() { door.close(); open.forEach { runCatching { it.close() } } }
    }

    private suspend fun lives(day: Day): Told {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val anthropic = day.wire == "anthropic"
        val provider = Provider(anthropic, day.replies)
        try {
            val h = TestHolders.make(scope)
            // The tests share a folder: Ai's notes begin blank on each day.
            h.ai.files.write("MEMORY.md", "")
            val conn = AiConnection("c", if (anthropic) "anthropic" else "custom", model = "lamp", baseUrl = provider.at)
            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, factCheck = false, tiers = it.ai.tiers.copy(write = "allow"))) } }
            val backend: ModelBackend = if (anthropic) AnthropicBackend(KEY, provider.at) else OpenAiChatBackend(HttpClientFactory.create(), OpenAiEndpoint(provider.at, KEY))
            h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to backend
            suspend fun says(words: String, stop: Boolean) {
                withContext(Dispatchers.Main) { h.ai.send(words) }
                if (stop) { delay(1_500); withContext(Dispatchers.Main) { h.ai.stop() } }
                withTimeout(40_000) { while (h.ai.running) delay(20) }
            }
            says("Open the lanterns.", day.stop)
            val times = provider.asked.map { it.first }
            val s = h.ai.session!!
            val told = Told(
                day.name, times.size, times.zipWithNext { a, b -> ((b - a) / 1000.0).roundToInt() }, h.ai.problem?.first, h.ai.problem?.second ?: false, h.ai.notice,
                h.ai.draft + h.ai.queued.joinToString { "[${it.text}]" }, s.turns.flatMap(::shown), emptyList(), "${s.usage.input} ${s.usage.output}", null, "",
            )
            val before = s.turns.size
            says("And then?", false)
            val last = Json.parseToJsonElement(provider.asked.last().second) as JsonObject
            val notes = h.ai.files.read("MEMORY.md").orEmpty().lines().filter { "lantern" in it }
            return told.copy(notes = notes, refused = unsound(last, anthropic), next = h.ai.problem?.first ?: h.ai.session!!.turns.drop(before + 1).joinToString(" | ") { it.text })
        } finally {
            provider.close()
            scope.cancel()
        }
    }

    private fun shown(t: ChatTurn): List<String> = t.parts.mapNotNull { p ->
        when (p) {
            is Part.Text -> "${t.role.name.lowercase()}: ${p.text}"
            is Part.ToolUse -> "calls ${p.name} ${p.id} ${p.input}"
            is Part.ToolResult -> "answers ${p.id}${if (p.isError) " with an error" else ""}: ${p.content.take(120)}"
            else -> null
        }
    }.map { MADE.replace(it, "call_made") }.ifEmpty { listOf("${t.role.name.lowercase()} says nothing") }

    /** Why a provider as strict as each is would not take [asked]. */
    private fun unsound(asked: JsonObject, anthropic: Boolean): String? {
        fun JsonElement?.word(key: String) = ((this as? JsonObject)?.get(key) as? JsonPrimitive)?.contentOrNull
        val open = HashSet<String>()
        val ever = HashSet<String>()
        (asked["messages"] as JsonArray).forEachIndexed { n, m ->
            val role = m.word("role")
            val content = (m as JsonObject)["content"]
            val blocks = (content as? JsonArray).orEmpty()
            if (!anthropic && role == "tool") {
                if (!open.remove(m.word("tool_call_id"))) return "message $n answers a call nobody made"
                return@forEachIndexed
            }
            blocks.filter { it.word("type") == "tool_result" }.forEach { if (!open.remove(it.word("tool_use_id"))) return "message $n answers a call nobody just made" }
            if (open.isNotEmpty()) return "message $n does not answer $open"
            val calls = (m["tool_calls"] as? JsonArray).orEmpty() + blocks.filter { it.word("type") == "tool_use" }
            calls.forEach { val id = it.word("id").orEmpty(); if (!open.add(id) || anthropic && !ever.add(id)) return "message $n uses the id $id twice" }
            if (calls.isEmpty() && blocks.isEmpty() && (content as? JsonPrimitive)?.contentOrNull.isNullOrBlank()) return "message $n, the $role's, is empty"
            if (blocks.any { it.word("type") == "text" && it.word("text").isNullOrBlank() }) return "message $n has a text of nothing"
        }
        return if (open.isNotEmpty()) "nobody answered $open" else null
    }

    @Test
    fun aProvidersBadDays() = runBlocking {
        val folder = generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, "fixtures/ai") }.first { it.isDirectory }
        val days = Json.decodeFromString<List<Day>>(File(folder, "bad-days.json").readText())
        // A few at a time: a day of waits is a second or five of doing nothing.
        val few = Semaphore(1)
        val told = coroutineScope { days.map { day -> async(Dispatchers.Default) { few.withPermit { lives(day) } } }.awaitAll() }
        val text = Json { prettyPrint = true }.let { it.encodeToString(kotlinx.serialization.builtins.ListSerializer(Told.serializer()), told) } + "\n"
        val kept = File(folder, "bad-days-told.json")
        if (System.getenv("NEUE_BAD_DAYS_WRITE") == "1") kept.writeText(text)
        val was = Json.decodeFromString<List<Told>>(kept.readText())
        told.zip(was).forEach { (now, then) -> assertEquals(then, now) }
        assertEquals(was.size, told.size)
        assertTrue(told.none { KEY in it.toString() }, "a key is shown")
    }

    private companion object {
        const val KEY = "sk-made-up-5d1"

        /** An id the app made, another each time. */
        val MADE = Regex("call_[0-9a-z_]+")

        fun well(anthropic: Boolean): String = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n" + if (anthropic) {
            listOf(
                """message_start|{"type":"message_start","message":{"id":"m","type":"message","role":"assistant","model":"lamp","content":[],"stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":100,"output_tokens":1}}}""",
                """content_block_start|{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}""",
                """content_block_delta|{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Good."}}""",
                """content_block_stop|{"type":"content_block_stop","index":0}""",
                """message_delta|{"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":{"output_tokens":10}}""",
                """message_stop|{"type":"message_stop"}""",
            ).joinToString("") { "event: ${it.substringBefore('|')}\ndata: ${it.substringAfter('|')}\n\n" }
        } else {
            "data: {\"choices\":[{\"delta\":{\"content\":\"Good.\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":100,\"completion_tokens\":10}}\n\ndata: [DONE]\n\n"
        }
    }
}
