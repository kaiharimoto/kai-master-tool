package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.mcp.McpServerCore
import kotlinx.coroutines.test.runTest
import com.kaiharimoto.mastertool.core.ai.mcp.McpIcon
import com.kaiharimoto.mastertool.core.ai.mcp.McpReply
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.boolean
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class McpServerCoreTest {
    private val calls = mutableListOf<Part.ToolUse>()
    private val server = McpServerCore(
        tools = { listOf(AiTools.appState, AiTools.deleteDeck) },
        call = { c -> calls += c; Part.ToolResult(c.id, c.name, "state!", isError = c.name == "delete_deck") },
        instructions = "Use the app.",
    )

    private fun json(s: String) = Json.parseToJsonElement(s).jsonObject

    @Test
    fun initializeAnswersTheVersionAskedWhenItKnowsIt() = runTest {
        val reply = server.handle("""{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{}}}""")
        assertEquals(200, reply.status)
        val result = json(reply.body!!)["result"]!!.jsonObject
        assertEquals("2025-03-26", result["protocolVersion"]!!.jsonPrimitive.content)
        assertEquals("Use the app.", result["instructions"]!!.jsonPrimitive.content)
        val unknown = server.handle("""{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"2099-01-01"}}""")
        assertEquals(McpServerCore.VERSIONS.first(), json(unknown.body!!)["result"]!!.jsonObject["protocolVersion"]!!.jsonPrimitive.content)
        // No icons unless the server was given some: the CLIs' servers say none.
        assertEquals(null, result["serverInfo"]!!.jsonObject["icons"])
    }

    @Test
    fun iconsAreSaidInServerInfo() = runTest {
        val withIcons = McpServerCore(
            tools = { emptyList() }, call = { c -> Part.ToolResult(c.id, c.name, "") },
            icons = listOf(McpIcon("data:image/png;base64,AA==", "image/png", listOf("48x48")), McpIcon("data:image/svg+xml;base64,AA==", "image/svg+xml", listOf("any"), theme = "dark")),
        )
        val info = json(withIcons.handle("""{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}""").body!!)["result"]!!
            .jsonObject["serverInfo"]!!.jsonObject
        val icons = info["icons"]!!.jsonArray
        assertEquals(2, icons.size)
        assertEquals("image/png", icons[0].jsonObject["mimeType"]!!.jsonPrimitive.content)
        assertEquals("48x48", icons[0].jsonObject["sizes"]!!.jsonArray.single().jsonPrimitive.content)
        assertEquals(null, icons[0].jsonObject["theme"])
        assertEquals("dark", icons[1].jsonObject["theme"]!!.jsonPrimitive.content)
    }

    @Test
    fun notificationsAreAcknowledgedWithNoBody() = runTest {
        val reply = server.handle("""{"jsonrpc":"2.0","method":"notifications/initialized"}""")
        assertEquals(202, reply.status)
        assertNull(reply.body)
    }

    @Test
    fun toolsAreListedWithTheirSchemasAndDestruction() = runTest {
        val tools = json(server.handle("""{"jsonrpc":"2.0","id":3,"method":"tools/list"}""").body!!)["result"]!!.jsonObject["tools"]!!.jsonArray
        assertEquals(listOf("app_state", "delete_deck"), tools.map { it.jsonObject["name"]!!.jsonPrimitive.content })
        assertTrue(tools[1].jsonObject["annotations"]!!.jsonObject["destructiveHint"]!!.jsonPrimitive.boolean)
        assertEquals("object", tools[0].jsonObject["inputSchema"]!!.jsonObject["type"]!!.jsonPrimitive.content)
    }

    @Test
    fun aCallRunsTheToolAndCarriesItsError() = runTest {
        val ok = json(server.handle("""{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"app_state","arguments":{}}}""").body!!)
        assertEquals("state!", ok["result"]!!.jsonObject["content"]!!.jsonArray[0].jsonObject["text"]!!.jsonPrimitive.content)
        val bad = json(server.handle("""{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"delete_deck","arguments":{"deck_id":"x"}}}""").body!!)
        assertTrue(bad["result"]!!.jsonObject["isError"]!!.jsonPrimitive.boolean)
        assertEquals("x", calls.last().input["deck_id"]!!.jsonPrimitive.content)
        val missing = json(server.handle("""{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"nope"}}""").body!!)
        assertEquals(McpServerCore.INVALID_PARAMS, missing["error"]!!.jsonObject["code"]!!.jsonPrimitive.content.toInt())
    }

    @Test
    fun batchesAndGarbage() = runTest {
        val batch = server.handle("""[{"jsonrpc":"2.0","id":7,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/cancelled"}]""")
        assertEquals(1, Json.parseToJsonElement(batch.body!!).jsonArray.size)
        assertEquals(400, server.handle("not json").status)
        assertTrue(McpServerCore.authorised("Bearer abc", "abc"))
        assertTrue(!McpServerCore.authorised("Bearer abd", "abc"))
        assertTrue(!McpServerCore.authorised(null, "abc"))
    }

    @Test
    fun theOriginIsParsedWholeNeverSearched() {
        // No Origin is a CLI's request; an exact loopback origin is allowed.
        listOf(null, "http://127.0.0.1", "http://127.0.0.1:53682", "https://localhost", "http://LOCALHOST:8080", "http://[::1]:9000")
            .forEach { assertTrue(McpServerCore.originAllowed(it), "$it should pass") }
        // 1.0.99, the red team: the old check was a substring match, and each of these contains a loopback name.
        listOf(
            "http://127.0.0.1.evil.com", "http://localhost.attacker", "http://localhost.attacker:80", "https://evil.com/127.0.0.1",
            "http://evil.com?localhost", "http://127.0.0.1@evil.com", "http://localhost:80@evil.com", "http://evil-localhost",
            "http://127.0.0.1:99999", "http://127.0.0.1:0", "http://127.0.0.1:", "http://localhost/", "ws://localhost",
            "file://localhost", "null", "", " http://localhost", "http://127.0.0.2", "http://0.0.0.0",
        ).forEach { assertTrue(!McpServerCore.originAllowed(it), "$it should be refused") }
    }

    /** The JSON-RPC messages a reply carries: its body, or each event's data. */
    private fun messages(r: McpReply) =
        if (!r.events) listOf(json(r.body!!))
        else r.body!!.split("\n\n").filter { it.isNotBlank() }.map { e -> json(e.lines().single { it.startsWith("data: ") }.removePrefix("data: ")) }

    @Test
    fun aSessionWhoseListChangedUnderItIsToldSoAndNeverRefused() = runTest {
        // IMPROVEMENTS 68: kai's desk updated under a connected client; its list was fetched from the build before.
        var tools = listOf(AiTools.appState)
        val s = McpServerCore(tools = { tools }, call = { c -> Part.ToolResult(c.id, c.name, "state!") }, sessions = true)
        val init = s.handle("""{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}""")
        val session = init.headers[McpServerCore.SESSION_HEADER]!!
        assertTrue(json(init.body!!)["result"]!!.jsonObject["capabilities"]!!.jsonObject["tools"]!!.jsonObject["listChanged"]!!.jsonPrimitive.boolean)
        val list = json(s.handle("""{"jsonrpc":"2.0","id":2,"method":"tools/list"}""", session).body!!)["result"]!!.jsonObject
        assertEquals(McpServerCore.listPrint(list), session.substringBefore('-'), "stamped with the list it began on")
        val call = """{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"app_state","arguments":{}}}"""
        // The same list: answered as before.
        val plain = s.handle(call, session)
        assertFalse(plain.events)
        assertTrue(plain.headers.isEmpty())
        // The list changes (an update): the next request hears the notice first, then its answer; the first result says so.
        tools = listOf(AiTools.appState, AiTools.deleteDeck)
        val told = s.handle(call, session)
        assertEquals(200, told.status)
        assertTrue(told.events)
        val (notice, answer) = messages(told)
        assertEquals("notifications/tools/list_changed", notice["method"]!!.jsonPrimitive.content)
        assertEquals(null, notice["id"], "a notification")
        val text = answer["result"]!!.jsonObject["content"]!!.jsonArray[0].jsonObject["text"]!!.jsonPrimitive.content
        assertTrue(text.startsWith("state!") && McpServerCore.STALE_WORDS in text, text)
        // Told again until it lists; said in words once.
        val again = s.handle(call, session)
        assertTrue(again.events)
        assertFalse(McpServerCore.STALE_WORDS in messages(again).last().toString())
        // A ping is a request too.
        assertTrue(s.handle("""{"jsonrpc":"2.0","id":4,"method":"ping"}""", session).events)
        // Listing again: fresh.
        assertFalse(s.handle("""{"jsonrpc":"2.0","id":5,"method":"tools/list"}""", session).events)
        assertFalse(s.handle(call, session).events)
        // A session begun on another build's list: told too, never refused (no 404).
        val older = s.handle(call, "0123456789abcdef-1")
        assertEquals(200, older.status)
        assertTrue(older.events)
        // No session, or a notification: as before.
        assertFalse(s.handle(call, null).events)
        assertEquals(202, s.handle("""{"jsonrpc":"2.0","method":"notifications/initialized"}""", "0123456789abcdef-1").status)
        // Its DELETE lets it go: what it had listed is forgotten, and its stamp is read again.
        s.forget(session)
        assertTrue(s.handle(call, session).events, "forgotten: its stamp is read again, and the list changed since")
    }

    @Test
    fun theCommandLineAppsServersKeepNoSessions() = runTest {
        val init = server.handle("""{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}""")
        assertTrue(init.headers.isEmpty())
        assertFalse(json(init.body!!)["result"]!!.jsonObject["capabilities"]!!.jsonObject["tools"]!!.jsonObject["listChanged"]!!.jsonPrimitive.boolean)
        assertFalse(server.handle("""{"jsonrpc":"2.0","id":2,"method":"ping"}""", "0123456789abcdef-1").events)
    }
}
