package com.kaiharimoto.neue.perf

import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.lang.management.BufferPoolMXBean
import java.lang.management.ManagementFactory
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * What a crew of Ai leaves in the process (kai's PC, 2026-12-07: private bytes rose 70–90 MB with each crew and stayed, the
 * heap in use flat). Crews one after another in a process of their own whose heap may grow to 4 GB as kai's does, each a
 * scout working 24 rounds on a scripted model while its conversation grows to a few hundred kilobytes; after each, the
 * process's anonymous memory beside the heap the JVM has committed, the rest it has committed, direct buffers and threads.
 */
class CrewMemoryTest {
    /** Scripted models, no network: what the crew engine, its sessions, logs and traces leave. */
    @Test
    fun whatCrewsLeave() = probe("scripted")

    /** The app's own OpenAI-compatible backend and HTTP client, against a local server streaming as DeepSeek's does. */
    @Test
    fun whatCrewsOnTheWireLeave() = probe("wire")

    private fun probe(mode: String) {
        if (!File("/proc/self/status").isFile) return
        val java = File(System.getProperty("java.home"), "bin/java").path
        val command = listOf(
            java, "-Xmx4g", "-Djava.awt.headless=true", "-Duser.home=" + System.getProperty("user.home"),
            "-cp", System.getProperty("java.class.path"), CrewMemoryProbe::class.java.name, (System.getenv("NEUE_CREWS") ?: "12"), mode,
        )
        val process = ProcessBuilder(command).redirectErrorStream(true).start()
        val out = process.inputStream.bufferedReader().readText()
        process.waitFor()
        val lines = out.lines().filter { it.startsWith("CREW") }
        lines.forEach { println(it) }
        check(lines.size >= 4) { "the probe failed: ${out.takeLast(4000)}" }
        // The first crew warms the process (classes, compiled code, the allocator's arenas); after it, what each crew leaves.
        // The reading after the second is one of a figure that wanders by some 30 MB as it settles: over ten crews that is 3 MB a
        // crew, over the four there were it was the bound itself, with nothing left by any crew from the third on (25 December).
        val anon = lines.map { Regex("""anonymous (\d+) MB""").find(it)!!.groupValues[1].toLong() }
        val perCrew = (anon.last() - anon[2]).toDouble() / (anon.size - 3)
        println("CREW MEMORY ($mode): ${"%.1f".format(perCrew)} MB a crew after the second")
        assertTrue(perCrew < 6.0, "each crew left ${"%.1f".format(perCrew)} MB of anonymous memory: ${lines.joinToString("; ")}")
    }
}

/** Crews one after another, and what the process holds after each: `CREW n: …` lines. */
object CrewMemoryProbe {
    private const val MB = 1024 * 1024

    /** A scout that works [rounds] rounds, each a read and a long thought, then reports. */
    private class Worker(private val rounds: Int) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            val done = request.history.count { it.role == Role.ASSISTANT }
            if (done >= rounds) {
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Report: " + "a finding. ".repeat(200)), Usage(input = 1000, output = 200)))
            } else {
                val read = Part.ToolUse("r$done-" + UUID.randomUUID(), "search_cards", JsonObject(mapOf("query" to JsonPrimitive("Ash"))))
                val thought = Part.Text("Round $done: " + "the line goes like this, and then it turns. ".repeat(300))
                emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(thought, read)), Usage(input = 1000L + done * 500L, output = 300)))
            }
        }
    }

    private fun rssAnonMb(): Long = File("/proc/self/status").readLines().first { it.startsWith("RssAnon:") }.filter { it.isDigit() }.toLong() / 1024

    private fun reading(n: Int): String {
        repeat(2) { System.gc(); Thread.sleep(300) }
        val r = Runtime.getRuntime()
        val nonHeap = ManagementFactory.getMemoryMXBean().nonHeapMemoryUsage.committed / MB
        val direct = ManagementFactory.getPlatformMXBeans(BufferPoolMXBean::class.java).firstOrNull { it.name == "direct" }?.memoryUsed?.div(MB) ?: 0
        val threads = ManagementFactory.getThreadMXBean().threadCount
        val rss = rssAnonMb()
        val committed = r.totalMemory() / MB
        return "CREW $n: anonymous $rss MB, heap committed $committed MB (used ${(r.totalMemory() - r.freeMemory()) / MB}), " +
            "outside the heap ${rss - committed} MB, non-heap $nonHeap MB, direct $direct MB, $threads threads"
    }

    private suspend fun NeueHolders.tool(name: String, vararg args: Pair<String, Any>): Part.ToolResult =
        ai.host.run(Part.ToolUse("t-" + UUID.randomUUID(), name, buildJsonObject {
            args.forEach { (k, v) -> if (v is Int) put(k, v) else put(k, v.toString()) }
        }))

    /**
     * A Chat Completions server on this machine streaming as DeepSeek's does: a round's words in pieces, then a call of
     * `search_cards`, for [rounds] rounds; then a report. It reads every request whole, as a server must.
     */
    private fun server(rounds: Int): com.sun.net.httpserver.HttpServer {
        val server = com.sun.net.httpserver.HttpServer.create(java.net.InetSocketAddress("127.0.0.1", 0), 0)
        server.executor = java.util.concurrent.Executors.newFixedThreadPool(4)
        server.createContext("/v1/chat/completions") { ex ->
            val body = ex.requestBody.readBytes().decodeToString()
            val done = Regex(""""role"\s*:\s*"assistant"""").findAll(body).count()
            ex.responseHeaders.add("Content-Type", "text/event-stream")
            ex.sendResponseHeaders(200, 0)
            ex.responseBody.bufferedWriter().use { w ->
                fun send(json: String) { w.write("data: $json\n\n"); w.flush() }
                val words = "the line goes like this, and then it turns. ".repeat(12)
                repeat(25) { send("""{"choices":[{"index":0,"delta":{"content":"$words"}}]}""") }
                if (done < rounds) {
                    send("""{"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"call_$done","type":"function","function":{"name":"search_cards","arguments":"{\"query\":\"Ash\"}"}}]}}]}""")
                    send("""{"choices":[{"index":0,"delta":{},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":${1000 + body.length / 4},"completion_tokens":300}}""")
                } else {
                    send("""{"choices":[{"index":0,"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":${1000 + body.length / 4},"completion_tokens":300}}""")
                }
                w.write("data: [DONE]\n\n")
            }
        }
        server.start()
        return server
    }

    /** One that falls says why and ends: its server's threads would keep the program, and the test that reads it, for ever (a full disk, 28 December). */
    @JvmStatic
    fun main(args: Array<String>) {
        runCatching { probe(args) }.onFailure { it.printStackTrace(); System.exit(1) }
    }

    private fun probe(args: Array<String>) {
        val crews = args.firstOrNull()?.toIntOrNull() ?: 6
        val wire = args.getOrNull(1) == "wire"
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val served = if (wire) server(24) else null
        runBlocking {
            val h = TestHolders.make(scope)
            val conn = if (served != null) {
                AiConnection("c-wire", "compatible", model = "deepseek-chat", baseUrl = "http://127.0.0.1:${served.address.port}/v1")
            } else {
                AiConnection("c-mem", "anthropic", model = "scripted")
            }
            h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
            if (served == null) h.ai.agentBackends = { Worker(24) }
            println(reading(0))
            for (n in 1..crews) {
                h.ai.session = AiSession("s-mem-$n", turns = listOf(ChatTurn.user("Study the deck, crew $n")))
                val started = h.tool("agent_spawn", "role" to "scout", "brief" to "study $n", "steps" to 40)
                check(!started.isError) { started.content }
                val joined = h.tool("agent_wait", "seconds" to 120)
                check(!joined.isError) { joined.content }
                println(reading(n))
            }
            h.ai.stop()
        }
        scope.coroutineContext[kotlinx.coroutines.Job]?.cancel()
        served?.stop(0)
        System.exit(0)
    }
}
