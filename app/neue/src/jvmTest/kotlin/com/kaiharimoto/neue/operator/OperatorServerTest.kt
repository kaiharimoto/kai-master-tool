package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.mcp.McpServerCore
import com.kaiharimoto.mastertool.core.operator.OperatorProbe
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.net.ServerSocket
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.util.Base64
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The operator's server through the real HTTP stack on a free port (`K.md` §2 law 4, §3): the token, Origin, the tunnel's
 * header with the door shut and open, Claude's range, the throttle's lockout, and every tool answered — the screenshot as
 * an MCP image.
 */
class OperatorServerTest {
    private val desk = FakeDesk()
    private val server = OperatorServer(desk, OperatorHost(desk)).also { it.start(ServerSocket(0).use { s -> s.localPort }) }
    private val url = "http://127.0.0.1:${server.port}/mcp"
    private val http = HttpClient.newHttpClient()
    private val token get() = desk.token!!

    @AfterTest
    fun close() = server.stop()

    private fun post(body: String, auth: String? = "Bearer $token", cf: String? = null, origin: String? = null, session: String? = null): HttpResponse<String> {
        val b = HttpRequest.newBuilder(URI(url)).header("Content-Type", "application/json").POST(HttpRequest.BodyPublishers.ofString(body))
        auth?.let { b.header("Authorization", it) }
        session?.let { b.header(McpServerCore.SESSION_HEADER, it) }
        cf?.let { b.header("CF-Connecting-IP", it) }
        origin?.let { b.header("Origin", it) }
        return http.send(b.build(), HttpResponse.BodyHandlers.ofString())
    }

    private fun rpc(method: String, params: String = "{}", id: Int = 1) = """{"jsonrpc":"2.0","id":$id,"method":"$method","params":$params}"""

    private fun result(r: HttpResponse<String>): JsonObject = Json.parseToJsonElement(r.body()).jsonObject["result"]!!.jsonObject

    private fun call(tool: String, args: String = "{}", cf: String? = null): JsonObject {
        val r = post(rpc("tools/call", """{"name":"$tool","arguments":$args}"""), cf = cf)
        assertEquals(200, r.statusCode(), r.body())
        return result(r)
    }

    private fun text(o: JsonObject) = o["content"]!!.jsonArray.first().jsonObject["text"]!!.jsonPrimitive.content

    @Test
    fun theTokenIsAsked() {
        assertEquals(401, post(rpc("ping"), auth = null).statusCode())
        assertEquals(401, post(rpc("ping"), auth = "Bearer wrong").statusCode())
        assertEquals(200, post(rpc("ping")).statusCode())
        // Regenerated, the old one is refused from the next request.
        val old = token
        desk.token = "f".repeat(64)
        assertEquals(401, post(rpc("ping"), auth = "Bearer $old").statusCode())
        assertEquals(200, post(rpc("ping")).statusCode())
    }

    @Test
    fun oneMessageHoldsSoManyCallsAndNoMore() {
        fun calls(n: Int) = List(n) { rpc("tools/call", """{"name":"${OperatorTools.STATUS}","arguments":{}}""") }.joinToString(",", "[", "]")
        fun made() = desk.calls.count { it.tool == OperatorTools.STATUS }
        assertEquals(200, post(calls(OperatorServer.MOST_CALLS)).statusCode())
        assertEquals(OperatorServer.MOST_CALLS, made())
        assertEquals(413, post(calls(OperatorServer.MOST_CALLS + 1)).statusCode())
        assertEquals(OperatorServer.MOST_CALLS, made(), "none of it is begun")
    }

    @Test
    fun connectionsThatSendNoMoreDoNotShutTheDoor() {
        val idle = List(100) { java.net.Socket("127.0.0.1", server.port).apply { getOutputStream().write("POST /mcp HTTP/1.1\r\nHost: x\r\n".toByteArray()) } }
        try {
            val ask = HttpRequest.newBuilder(URI(url)).timeout(java.time.Duration.ofSeconds(10)).header("Authorization", "Bearer $token")
                .POST(HttpRequest.BodyPublishers.ofString(rpc("ping"))).build()
            assertEquals(200, http.send(ask, HttpResponse.BodyHandlers.ofString()).statusCode())
        } finally {
            idle.forEach { it.close() }
        }
    }

    @Test
    fun whatDecidesWhoMayComeInIsSaidOnce() {
        fun twice(name: String, first: String, then: String): Int {
            val b = HttpRequest.newBuilder(URI(url)).POST(HttpRequest.BodyPublishers.ofString(rpc("ping")))
            if (name != "Authorization") b.header("Authorization", "Bearer $token")
            return http.send(b.header(name, first).header(name, then).build(), HttpResponse.BodyHandlers.ofString()).statusCode()
        }
        assertEquals(400, twice("Authorization", "Bearer $token", "Bearer x"))
        assertEquals(400, twice("Origin", "http://127.0.0.1", "https://evil.example"))
        assertEquals(400, twice("CF-Connecting-IP", "160.79.104.1", "127.0.0.1"))
    }

    @Test
    fun aWebPagesOriginIsRefused() {
        assertEquals(403, post(rpc("ping"), origin = "https://evil.example").statusCode())
        assertEquals(200, post(rpc("ping"), origin = "http://localhost:5173").statusCode())
    }

    @Test
    fun theTunnelIsRefusedWhileTheDoorIsShutAndOutsideClaudesRange() {
        assertEquals(403, post(rpc("ping"), cf = "160.79.104.20").statusCode(), "door off, even with the token")
        desk.prefs = desk.prefs.copy(door = true)
        assertEquals(403, post(rpc("ping"), cf = "203.0.113.9").statusCode(), "outside 160.79.104.0/21")
        assertEquals(200, post(rpc("ping"), cf = "160.79.104.20").statusCode())
        assertEquals(401, post(rpc("ping"), cf = "160.79.104.20", auth = null).statusCode())
        desk.prefs = desk.prefs.copy(onlyClaude = false)
        assertEquals(200, post(rpc("ping"), cf = "203.0.113.9").statusCode())
        assertTrue(desk.calls.any { it.door == "tunnel" && it.address == "160.79.104.20" && it.tool == "ping" })
    }

    @Test
    fun fiveWrongTokensLockAnAddressAndOnlyThatOne() {
        desk.prefs = desk.prefs.copy(door = true, onlyClaude = false)
        repeat(5) { assertEquals(401, post(rpc("ping"), auth = "Bearer no", cf = "198.51.100.7").statusCode()) }
        assertEquals(429, post(rpc("ping"), auth = "Bearer no", cf = "198.51.100.7").statusCode(), "locked: a wrong token waits")
        assertEquals(200, post(rpc("ping"), cf = "198.51.100.7").statusCode(), "the right one never does")
        assertEquals(200, post(rpc("ping"), cf = "198.51.100.8").statusCode(), "another address is not")
        assertEquals(200, post(rpc("ping")).statusCode(), "nor this computer")
        server.stop()
        assertTrue(desk.refusals.filter { it.address == "198.51.100.7" }.sumOf { it.count } >= 6, "refusals are counted, apart")
        assertTrue(desk.calls.none { it.tool == "refused" }, "and never among the calls")
    }

    @Test
    fun getIs405AndDeleteIs200() {
        val get = http.send(HttpRequest.newBuilder(URI(url)).header("Authorization", "Bearer $token").GET().build(), HttpResponse.BodyHandlers.ofString())
        assertEquals(405, get.statusCode())
        val del = http.send(HttpRequest.newBuilder(URI(url)).header("Authorization", "Bearer $token").DELETE().build(), HttpResponse.BodyHandlers.ofString())
        assertEquals(200, del.statusCode())
    }

    @Test
    fun initializeListsTheToolsWithTheirHints() {
        val init = result(post(rpc("initialize", """{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}""")))
        assertEquals("neue-desk", init["serverInfo"]!!.jsonObject["name"]!!.jsonPrimitive.content)
        // Its own icons, inside the answer (MCP 2025-11-25): Ai's mark in four sizes, PNGs as data, nothing fetched.
        val icons = init["serverInfo"]!!.jsonObject["icons"]!!.jsonArray.map { it.jsonObject }
        assertEquals(listOf("48x48", "96x96", "192x192", "512x512"), icons.map { it["sizes"]!!.jsonArray.single().jsonPrimitive.content })
        icons.forEach { assertTrue(it["src"]!!.jsonPrimitive.content.startsWith("data:image/png;base64,iVBORw0KGgo"), it.toString().take(80)) }
        assertTrue("ai/crews/<conversation>/log" in init["instructions"]!!.jsonPrimitive.content)
        // kai, 2026-12: every connection looks for improvements and writes them down.
        assertTrue("docs/IMPROVEMENTS.md" in init["instructions"]!!.jsonPrimitive.content)
        val tools = result(post(rpc("tools/list")))["tools"]!!.jsonArray.map { it.jsonObject }
        assertEquals(OperatorTools.names, tools.map { it["name"]!!.jsonPrimitive.content }.toSet())
        tools.forEach { t ->
            val name = t["name"]!!.jsonPrimitive.content
            val hint = if (name in OperatorTools.operateNames) "destructiveHint" else "readOnlyHint"
            assertEquals("true", t["annotations"]!!.jsonObject[hint]!!.jsonPrimitive.content, t.toString())
        }
        assertTrue(desk.calls.any { it.tool == "initialize" })
    }

    /** A campaign leaves a log a unit, and a listing is asked for all night: what was last written before the ends told is not read. */
    @Test
    fun theLastEndsAreReadFromTheLogsLastWritten() {
        fun log(crew: String, written: Long, ended: Long) {
            val f = java.io.File(desk.data, "ai/crews/$crew/log-1.jsonl").apply { parentFile.mkdirs() }
            f.writeText(
                """{"seq":1,"at":1,"from":"x","kind":"spawned","text":"Work","role":"worker","parent":"root"}""" + "\n" +
                    """{"seq":2,"at":$ended,"from":"x","kind":"ended","state":"failed","text":"Late"}""" + "\n",
            )
            f.setLastModified(written)
        }
        java.io.File(desk.data, "ai/crews").deleteRecursively()
        for (n in 1L..30L) log("m%02d".format(n), n * 10_000 + 5_000, n * 10_000)
        // No log can hold an end later than itself: one that says so was not opened.
        log("m00", 5_000, 900_000)
        fun ends(input: String) = Regex("crew (m\\d+)").findAll(text(call(OperatorTools.RUNS, input)).substringAfter("Ends lately:")).map { it.groupValues[1] }.toList()
        assertEquals((30 downTo 21).map { "m$it" }, ends("{}"))
        assertEquals((30 downTo 26).map { "m$it" }, ends("""{"brief":true}"""))
    }

    @Test
    fun everyToolAnswers() {
        assertTrue("conn-1: anthropic" in text(call(OperatorTools.STATUS)))
        assertTrue("Stalled: no progress in 20 minutes" in text(call(OperatorTools.STATUS)), "the last ends with their reasons")
        assertTrue("crews/" in text(call(OperatorTools.FILES, """{"path":"ai","depth":2}""")))
        assertTrue("line 400" in text(call(OperatorTools.READ, """{"path":"logs/neue.log","tail":5}""")))
        assertTrue("stalled" in text(call(OperatorTools.LOG, """{"grep":"stalled"}""")))
        val runs = text(call(OperatorTools.RUNS, """{"id":"c1"}"""))
        assertTrue("t2 · writer · failed · lane cli:conn-2" in runs, runs)
        assertTrue("END: Stalled: no progress in 20 minutes" in runs)
        assertTrue("ai/crews/c1/t2/session.json" in runs)
        assertTrue("Overnight" in text(call(OperatorTools.RUNS)))
        assertTrue("operated desk_note for " in text(call(OperatorTools.NOTE, """{"text":"hello"}""")))
        assertEquals(OperatorTools.NOTE, desk.operated.last().first)
        assertTrue("refused its key" in text(call(OperatorTools.RUNS, """{"id":"camp1"}""")))
        assertTrue("\"theme\"" in text(call(OperatorTools.PREFS)))
        val refused = call(OperatorTools.READ, """{"path":"secrets/credentials.json"}""")
        assertEquals("true", refused["isError"]!!.jsonPrimitive.content)
        assertFalse(FakeDesk.SECRET in refused.toString())
        val ok = desk.calls.filter { it.tool == OperatorTools.READ }
        assertTrue(ok.any { it.ok } && ok.any { !it.ok }, "each call is written down, ok or failed")
    }

    @Test
    fun aLongAnswerPagesAndContinues() {
        java.io.File(desk.data, "big.log").writeText((1..3000).joinToString("\n") { "a line of the log, number $it" })
        val first = text(call(OperatorTools.READ, """{"path":"big.log"}"""))
        assertTrue(first.length <= 15_000 + 400, "${first.length}")
        val next = Regex("""offset=(\d+)""").find(first)!!.groupValues[1]
        val second = text(call(OperatorTools.READ, """{"path":"big.log","offset":$next}"""))
        assertTrue("number 3000" in second || "offset=" in second)
    }

    @Test
    fun theScreenshotIsAnImage() {
        val r = call(OperatorTools.SCREENSHOT)
        val image = r["content"]!!.jsonArray.map { it.jsonObject }.single { it["type"]!!.jsonPrimitive.content == "image" }
        assertEquals("image/jpeg", image["mimeType"]!!.jsonPrimitive.content)
        assertTrue(Base64.getDecoder().decode(image["data"]!!.jsonPrimitive.content).contentEquals(desk.picture.getOrThrow()))
    }

    @Test
    fun theProbeAnswersItsOwnNonceThroughTheTunnelOnly() {
        fun probe(n: String, cf: String?): HttpResponse<String> {
            val b = HttpRequest.newBuilder(URI("http://127.0.0.1:${server.port}${OperatorProbe.PATH}?n=$n")).GET()
            cf?.let { b.header("CF-Connecting-IP", it) }
            return http.send(b.build(), HttpResponse.BodyHandlers.ofString())
        }
        desk.nonce = "abc123"
        assertEquals(404, probe("abc123", null).statusCode(), "from this computer directly: no")
        assertEquals(403, probe("abc123", "203.0.113.1").statusCode(), "door shut")
        desk.prefs = desk.prefs.copy(door = true)
        assertEquals(404, probe("nope", "203.0.113.1").statusCode())
        val ok = probe("abc123", "203.0.113.1")
        assertEquals(200, ok.statusCode())
        assertEquals(OperatorProbe.answer("abc123"), ok.body())
    }

    @Test
    fun aPictureInTheDataFolderComesBackAsASmallerJpeg() {
        val png = org.jetbrains.skia.Surface.makeRasterN32Premul(2000, 1000).let { s ->
            s.canvas.clear(-16777216)
            s.makeImageSnapshot().encodeToData(org.jetbrains.skia.EncodedImageFormat.PNG)!!.bytes
        }
        java.io.File(desk.data, "pictures/board.png").writeBytes(png)
        val r = call(OperatorTools.READ, """{"path":"pictures/board.png"}""")
        val image = r["content"]!!.jsonArray.map { it.jsonObject }.single { it["type"]!!.jsonPrimitive.content == "image" }
        val jpeg = org.jetbrains.skia.Image.makeFromEncoded(Base64.getDecoder().decode(image["data"]!!.jsonPrimitive.content))
        assertEquals(1280, jpeg.width)
        assertEquals(640, jpeg.height)
    }

    @Test
    fun theRightTokenIsNeverLockedOutHere() {
        // A local program or a page knocking with a wrong token five times locks 127.0.0.1 for wrong tokens only.
        repeat(5) { assertEquals(401, post(rpc("ping"), auth = "Bearer nope").statusCode()) }
        assertEquals(429, post(rpc("ping"), auth = "Bearer nope").statusCode())
        assertEquals(200, post(rpc("ping")).statusCode(), "kai's Claude Code still comes in")
    }

    @Test
    fun aPagesGetIsAnsweredBeforeAnythingIsCounted() {
        repeat(20) {
            val get = http.send(HttpRequest.newBuilder(URI(url)).GET().build(), HttpResponse.BodyHandlers.ofString())
            assertEquals(405, get.statusCode())
        }
        repeat(4) { assertEquals(401, post(rpc("ping"), auth = "Bearer nope").statusCode(), "the GETs counted for nothing") }
        server.stop()
        assertTrue(desk.refusals.sumOf { it.count } == 4, desk.refusals.toString())
    }

    @Test
    fun theTunnelNeverStarvesThisComputersDoor() {
        // A flood through desk.labrynth.info, the door shut: refused there, and local Claude Code untouched.
        var throttled = 0
        repeat(260) { if (post(rpc("ping"), cf = "203.0.113.50").statusCode() == 429) throttled++ }
        assertTrue(throttled > 0, "the tunnel's own budget ran out")
        assertEquals(200, post(rpc("ping")).statusCode())
        assertTrue(desk.calls.size < 5, "a flood is never written a line a knock: ${desk.calls.size}")
    }

    @Test
    fun aKeyNeverComesOutAPieceAtATime() {
        val key = FakeDesk.SECRET
        // A key pasted in a conversation, placed across the first page's edge.
        val before = "a".repeat(14_690)
        java.io.File(desk.data, "ai/sessions").mkdirs()
        java.io.File(desk.data, "ai/sessions/s1.json").writeText(before + key + "b".repeat(20_000) + "\nline with $key in it\n")
        val pages = StringBuilder()
        var offset = 0
        while (true) {
            val t = text(call(OperatorTools.READ, """{"path":"ai/sessions/s1.json","offset":$offset}"""))
            pages.append(t)
            val next = Regex("""offset=(\d+)""").find(t)?.groupValues?.get(1)?.toInt() ?: break
            offset = next
        }
        assertFalse(key in pages.toString().replace(Regex("\\s|\\[Characters[^\\]]*\\]"), ""), "a key across a page's edge")
        // A character at a time.
        val chars = (0 until 60).joinToString("") { i ->
            Regex("""<untrusted[^>]*>\s*([\s\S]*?)\s*</untrusted>""").find(
                text(call(OperatorTools.READ, """{"path":"ai/sessions/s1.json","offset":${14_680 + i},"limit":1}""")),
            )?.groupValues?.get(1)?.take(1).orEmpty()
        }
        assertFalse(key.take(12) in chars, chars)
        // Grep as an oracle on guessed prefixes.
        listOf("sk-ant", "sk-ant-P", key.take(20), key).forEach { guess ->
            val t = text(call(OperatorTools.READ, """{"path":"ai/sessions/s1.json","grep":"$guess"}"""))
            assertFalse("line with" in t, "grep '$guess' answered: $t")
        }
    }

    @Test
    fun aRunIdNeverLeavesItsFolder() {
        listOf("../../secrets", "..", "a/b", "..\\secrets").forEach { id ->
            val r = call(OperatorTools.RUNS, """{"id":"${id.replace("\\", "\\\\")}"}""")
            assertFalse(FakeDesk.SECRET in r.toString(), id)
        }
        assertEquals("true", call(OperatorTools.RUNS, """{"id":"../../secrets"}""")["isError"]!!.jsonPrimitive.content)
    }

    @Test
    fun aSessionBegunOnAnotherBuildsToolsHearsTheyChanged() {
        // IMPROVEMENTS 68: kai's desk updated under a connected client, whose list came from the build before.
        val init = post(rpc("initialize", """{"protocolVersion":"2025-06-18"}"""))
        val session = init.headers().firstValue(McpServerCore.SESSION_HEADER).orElse(null)
        assertTrue(session != null && session.length <= OperatorServer.MAX_SESSION, "a session at initialize: $session")
        val fresh = post(rpc("tools/call", """{"name":"${OperatorTools.HELLO}","arguments":{}}"""), session = session)
        assertTrue(fresh.headers().firstValue("Content-Type").orElse("").startsWith("application/json"), "this build's list: answered as before")
        // A session stamped with another list's print, as one begun on the build before is: the notice, then the answer.
        val stale = post(rpc("tools/call", """{"name":"${OperatorTools.HELLO}","arguments":{}}"""), session = "0123456789abcdef-1")
        assertEquals(200, stale.statusCode(), "never refused")
        assertTrue(stale.headers().firstValue("Content-Type").orElse("").startsWith("text/event-stream"), stale.headers().map().toString())
        val events = stale.body().split("\n\n").filter { it.isNotBlank() }.map { e ->
            Json.parseToJsonElement(e.lines().single { it.startsWith("data: ") }.removePrefix("data: ")).jsonObject
        }
        assertEquals("notifications/tools/list_changed", events.first()["method"]!!.jsonPrimitive.content)
        assertTrue("contract v${OperatorTools.CONTRACT}" in text(events.last()["result"]!!.jsonObject))
        // Its DELETE is answered, and a request without a session as before.
        val delete = http.send(
            HttpRequest.newBuilder(URI(url)).header("Authorization", "Bearer $token").header(McpServerCore.SESSION_HEADER, session).DELETE().build(),
            HttpResponse.BodyHandlers.ofString(),
        )
        assertEquals(200, delete.statusCode())
        assertTrue(post(rpc("ping")).headers().firstValue("Content-Type").orElse("").startsWith("application/json"))
    }
}
