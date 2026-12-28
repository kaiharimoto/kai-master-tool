package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.mcp.McpReply
import com.kaiharimoto.mastertool.core.ai.mcp.McpServerCore
import com.kaiharimoto.mastertool.core.ai.remote.DoorThrottle
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.threads
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAddress
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorCodes
import com.kaiharimoto.mastertool.core.operator.OperatorLock
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.operator.OperatorDoor
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorProbe
import com.kaiharimoto.mastertool.core.operator.RefusalTally
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.operator.TokenLockout
import com.kaiharimoto.neue.platform.LocalHttp
import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import java.util.concurrent.SynchronousQueue
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit
import kotlin.coroutines.AbstractCoroutineContextElement
import kotlin.coroutines.CoroutineContext

/**
 * The operator's server (Phase K, `K.md` §1): Streamable HTTP in [McpServerCore]'s plain form at `/mcp` on 127.0.0.1 —
 * every POST answered with one JSON body (or, for a session whose tool list changed under it, the list's notice then the
 * answer, as events: IMPROVEMENTS 68), GET 405, DELETE 200 — behind [OperatorDoor] (who may knock), [DoorThrottle] (how
 * often) and [TokenLockout] (five wrong tokens and the address waits). Every request is written down ([OperatorDesk.called]),
 * refusals included. `/probe-neue-desk` answers Settings' Test alone ([OperatorProbe]).
 */
class OperatorServer(private val desk: OperatorDesk, private val host: OperatorHost) {
    private var server: HttpServer? = null
    private var pool: java.util.concurrent.ExecutorService? = null
    /** This computer's own door and the tunnel's, each its own budget (the review). */
    private val hereThrottle = DoorThrottle(perAddress = 600, total = 600, open = 16, openPerAddress = 16)
    private val tunnelThrottle = DoorThrottle(perAddress = 240, total = 600, open = 16, openPerAddress = 8)
    private val tally = RefusalTally()
    private val lockout = TokenLockout()
    private val core = McpServerCore(
        tools = { OperatorTools.served },
        call = { use -> called(use) },
        serverName = "neue-desk",
        serverVersion = desk.version,
        instructions = OperatorTools.INSTRUCTIONS,
        pictures = true,
        icons = OperatorIcons.all,
        // IMPROVEMENTS 68: a session stamped with the tool list it began on, told when that list changed under it (an update).
        sessions = true,
    )

    val port: Int get() = server?.address?.port ?: 0

    fun start(port: Int) {
        stop()
        // Loopback only: Cloudflare's tunnel dials localhost; nothing on the network reaches this socket.
        val s = LocalHttp.create(port)
        // A connection holds a thread from its first byte. Those that send no more must not take them all: the throttles let in few.
        val p = ThreadPoolExecutor(0, THREADS, 30, TimeUnit.SECONDS, SynchronousQueue(), Background.threads("Claude at your desk"))
        s.executor = p
        s.createContext("/mcp") { ex -> serve(ex) }
        s.createContext(OperatorProbe.PATH) { ex -> probe(ex) }
        s.start()
        server = s
        pool = p
    }

    fun stop() {
        runCatching { synchronized(tally) { tally.all() }.takeIf { it.isNotEmpty() }?.let(desk::refused) }
        server?.stop(0)
        server = null
        pool?.shutdownNow()
        pool = null
    }

    /** Who knocked, carried to the tool's call so it is written down with its door and address. */
    private class Knock(val way: OperatorDoor.Way, val address: String, val client: String) : AbstractCoroutineContextElement(Key) {
        companion object Key : CoroutineContext.Key<Knock>
    }

    private fun serve(ex: HttpExchange) {
        val peer = ex.remoteAddress?.address?.hostAddress.orEmpty()
        val cf = ex.requestHeaders.getFirst(LoungeAddress.HEADER)
        val client = ex.requestHeaders.getFirst("User-Agent").orEmpty().take(80)
        val started = System.currentTimeMillis()
        val tunnel = !cf.isNullOrBlank()
        val way = if (tunnel) OperatorDoor.Way.TUNNEL else OperatorDoor.Way.HERE
        try {
            if (ex.requestURI.path != "/mcp") return answer(ex, McpReply(404, null))
            // Only POST and DELETE are the protocol's; a page's <img> GET or a HEAD is answered before anything is counted
            // or written down, so it can never count toward a lockout (the review).
            if (ex.requestMethod != "POST" && ex.requestMethod != "DELETE") {
                ex.responseHeaders.add("Allow", "POST, DELETE")
                return answer(ex, McpReply(405, null))
            }
            // Said twice, what decides who may come in has no one meaning.
            if (DECIDES.any { (ex.requestHeaders[it]?.size ?: 0) > 1 }) return answer(ex, McpReply(400, null))
            // Counted per address before anything is read — the visitor's when Cloudflare names one from this computer —
            // and in two budgets: the tunnel's traffic never starves this computer's own door (the review).
            val counted = LoungeAddress.of(peer, cf)
            val throttle = if (tunnel) tunnelThrottle else hereThrottle
            val busy = synchronized(throttle) { throttle.admit(counted, started) }
            if (busy != null) {
                refuse(started, way, counted, busy)
                return answer(ex, McpReply(429, null))
            }
            try {
                admitted(ex, peer, cf, client, started)
            } finally {
                synchronized(throttle) { throttle.release(counted) }
            }
        } catch (t: Throwable) {
            runCatching { ex.sendResponseHeaders(500, -1) }
        } finally {
            ex.close()
        }
    }

    private fun admitted(ex: HttpExchange, peer: String, cf: String?, client: String, started: Long) {
        val v = OperatorDoor.knock(
            peer, cf, ex.requestHeaders.getFirst("Origin"), ex.requestHeaders.getFirst("Authorization"), desk.token(), desk.prefs(),
        ) { a -> synchronized(lockout) { lockout.waitMs(a, System.currentTimeMillis()) } }
        if (!v.open) {
            if (v.badToken) synchronized(lockout) { lockout.failed(v.address, System.currentTimeMillis()) }
            refuse(started, v.way, v.address, v.why.orEmpty().ifBlank { "refused (${v.status})" })
            if (v.status == 401) ex.responseHeaders.add("WWW-Authenticate", "Bearer")
            return answer(ex, McpReply(v.status, null))
        }
        flushRefusals(started)
        val session = ex.requestHeaders.getFirst(McpServerCore.SESSION_HEADER)?.take(MAX_SESSION)
        if (ex.requestMethod == "DELETE") {
            runBlocking { core.forget(session) }
            return answer(ex, McpReply(200, null))
        }
        val bytes = ex.requestBody.readNBytes(MAX_BODY + 1)
        if (bytes.size > MAX_BODY) return answer(ex, McpReply(413, null))
        val body = bytes.decodeToString()
        val methods = methods(body)
        // One knock may not stand for thousands: each call is written down, and may ask the window for its picture (B826).
        if (methods.size > MOST_CALLS) {
            refuse(started, v.way, v.address, "too many calls in one message")
            return answer(ex, McpReply(413, "At most $MOST_CALLS calls in one message."))
        }
        // The methods that are not a tool's call are written down here; a tool's, with its time, where it runs.
        methods.filter { it != "tools/call" && !it.startsWith("notifications/") }.forEach { m ->
            desk.called(OperatorCall(started, v.way.word, v.address, m, ok = true, client = client))
        }
        val reply = runBlocking(Dispatchers.IO + Knock(v.way, v.address, client)) { core.handle(body, session) }
        answer(ex, reply)
    }

    /** A refusal counted, never a line each; the minutes before this one written. */
    private fun refuse(now: Long, way: OperatorDoor.Way, address: String, why: String) {
        val due = synchronized(tally) { tally.add(now, way.word, address, why) }
        if (due.isNotEmpty()) desk.refused(due)
    }

    /** The refusals of minutes gone by, written (on every admitted request, and when the server stops). */
    fun flushRefusals(now: Long = System.currentTimeMillis()) {
        val due = synchronized(tally) { tally.due(now) }
        if (due.isNotEmpty()) desk.refused(due)
    }

    private suspend fun called(use: Part.ToolUse): Part.ToolResult {
        val k = currentCoroutineContext()[Knock]
        val t0 = System.currentTimeMillis()
        val result = host.call(use, "${k?.way?.word ?: "?"} ${k?.address ?: "?"}")
        desk.called(
            OperatorCall(
                t0, k?.way?.word ?: "?", k?.address ?: "?", use.name, OperatorLog.inputFor(use.name, use.input), ok = !result.isError,
                ms = System.currentTimeMillis() - t0, client = k?.client.orEmpty(), why = if (result.isError) result.content.take(200) else "",
                code = if (result.isError) OperatorCodes.of(result.content) else "",
                // What a read covered, by code (S5): a Keep after an Ai message is held to a read of Claude's own after it.
                reads = if (result.isError) emptyList() else OperatorLock.readTargets(use.name, ToolArgs.string(use.input, "id"), ToolArgs.string(use.input, "path")),
                // What an operate call is, by code (the second review, L10): `because` is written only on one that acts.
                reach = if (use.name in OperatorTools.operateNames) OperatorLock.reachOf(use.name, use.input).name.lowercase() else "",
            ),
        )
        return result
    }

    /** Settings' Test: its own nonce, through the tunnel only, and only while the door is open. Nothing else. */
    private fun probe(ex: HttpExchange) {
        try {
            val peer = ex.remoteAddress?.address?.hostAddress.orEmpty()
            val cf = ex.requestHeaders.getFirst(LoungeAddress.HEADER)
            val own = LoungeAddress.parse(peer)
            val n = (ex.requestURI.rawQuery ?: "").split('&').firstOrNull { it.startsWith("n=") }?.removePrefix("n=")
            val pending = desk.probeNonce()
            when {
                own == null || !LoungeAddress.loopback(own) || cf.isNullOrBlank() || ex.requestMethod != "GET" -> answerText(ex, 404, "")
                pending == null || n == null || !OperatorDoor.same(n, pending) -> answerText(ex, 404, "")
                !desk.prefs().door -> answerText(ex, 403, OperatorProbe.CLOSED)
                else -> answerText(ex, 200, OperatorProbe.answer(pending))
            }
        } catch (t: Throwable) {
            runCatching { ex.sendResponseHeaders(500, -1) }
        } finally {
            ex.close()
        }
    }

    private fun answer(ex: HttpExchange, reply: McpReply) {
        val bytes = reply.body?.toByteArray()
        reply.headers.forEach { (k, v) -> ex.responseHeaders.add(k, v) }
        if (bytes != null) ex.responseHeaders.add("Content-Type", if (reply.events) "text/event-stream" else "application/json")
        ex.sendResponseHeaders(reply.status, bytes?.size?.toLong() ?: -1L)
        bytes?.let { ex.responseBody.use { out -> out.write(it) } }
    }

    private fun answerText(ex: HttpExchange, status: Int, text: String) {
        val bytes = text.toByteArray()
        ex.responseHeaders.add("Content-Type", "text/plain")
        ex.sendResponseHeaders(status, if (bytes.isEmpty()) -1L else bytes.size.toLong())
        if (bytes.isNotEmpty()) ex.responseBody.use { it.write(bytes) }
    }

    private fun methods(body: String): List<String> = runCatching {
        when (val e = json.parseToJsonElement(body)) {
            is JsonObject -> listOfNotNull((e["method"] as? JsonPrimitive)?.contentOrNull)
            is JsonArray -> e.mapNotNull { ((it as? JsonObject)?.get("method") as? JsonPrimitive)?.contentOrNull }
            else -> emptyList()
        }
    }.getOrDefault(emptyList())

    companion object {
        const val MAX_BODY = 1024 * 1024

        /** The most connections answered at once; one more is closed. */
        const val THREADS = 256

        private val DECIDES = listOf("Authorization", "Origin", LoungeAddress.HEADER)

        /** The most calls in one message: a batch of them is one knock at the door. */
        const val MOST_CALLS = 50

        /** The longest session id kept: the core makes ones of at most 33 characters; a longer header is cut, never trusted. */
        const val MAX_SESSION = 128
        private val json = Json { ignoreUnknownKeys = true }
    }
}
