package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.mcp.McpServerCore
import com.kaiharimoto.mastertool.core.ai.schema
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The operator's door decided (`K.md` §2 law 4), its lockout, its refused paths (law 5) and paging (§3). */
class OperatorDoorTest {
    private val token = "ab".repeat(32)
    private val on = OperatorPrefs(on = true)
    private val door = on.copy(door = true)
    private fun knock(peer: String = "127.0.0.1", cf: String? = null, origin: String? = null, auth: String? = "Bearer $token", prefs: OperatorPrefs = on, locked: Long = 0) =
        OperatorDoor.knock(peer, cf, origin, auth, token, prefs) { locked }

    @Test
    fun hereTakesTheTokenAndALoopbackOrigin() {
        assertTrue(knock().open)
        assertEquals(OperatorDoor.Way.HERE, knock().way)
        assertEquals(401, knock(auth = null).status)
        assertEquals(401, knock(auth = "Bearer nope").status)
        assertEquals(401, knock(auth = token).status, "the word Bearer is part of it")
        assertTrue(knock(origin = "http://localhost:3000").open)
        assertEquals(403, knock(origin = "https://evil.example").status)
        assertEquals(403, knock(origin = "http://127.0.0.1.evil.com").status)
        assertTrue(knock(peer = "::1").open)
    }

    @Test
    fun throughTheDoorOnlyWhenItIsOpenAndOnlyFromClaude() {
        assertEquals(403, knock(cf = "160.79.104.10").status, "door off: refused even with the token")
        assertEquals(403, knock(cf = "8.8.8.8", prefs = door).status, "outside 160.79.104.0/21")
        assertEquals(403, knock(cf = "160.79.112.1", prefs = door).status, "just past the /21")
        val inside = knock(cf = "160.79.111.254", prefs = door)
        assertTrue(inside.open)
        assertEquals(OperatorDoor.Way.TUNNEL, inside.way)
        assertEquals("160.79.111.254", inside.address)
        assertEquals(401, knock(cf = "160.79.104.10", prefs = door, auth = null).status)
        assertTrue(knock(cf = "8.8.8.8", prefs = door.copy(onlyClaude = false)).open, "Only Claude's servers off")
        assertTrue(knock(cf = "::ffff:160.79.104.1", prefs = door).open)
        assertEquals(403, knock(cf = "not an address", prefs = door).status)
    }

    @Test
    fun aHeaderFromAPeerThatIsNotThisComputerIsNeverBelieved() {
        assertEquals(403, knock(peer = "192.168.1.20", cf = "160.79.104.10", prefs = door).status)
        assertEquals(403, knock(peer = "160.79.104.10", prefs = door).status)
    }

    @Test
    fun theRightTokenIsNeverRefusedByALockout() {
        // A page's <img>, a local program or a stranger's wrong connector on Anthropic's shared egress may lock the address:
        // kai's own token still comes in (the review).
        assertTrue(knock(locked = 60_000).open)
        assertTrue(knock(cf = "160.79.104.10", prefs = door, locked = 60_000).open)
        assertEquals(429, knock(locked = 60_000, auth = "Bearer wrong").status)
        assertEquals(429, knock(locked = 60_000, auth = null).status)
        assertEquals(401, knock(auth = "Bearer wrong").status)
    }

    @Test
    fun aTunnelVisitorOnIpv6IsCountedByItsSlash64() {
        val v = knock(cf = "2001:db8:1:2:aaaa::1", prefs = door.copy(onlyClaude = false))
        assertTrue(v.open)
        assertEquals("2001:db8:1:2::/64", v.address)
    }

    @Test
    fun refusalsAreCountedAMinuteAtATime() {
        val t = RefusalTally()
        repeat(500) { assertTrue(t.add(60_000L + it, "tunnel", "1.2.3.4", "no token").isEmpty()) }
        t.add(61_000, "tunnel", "5.6.7.8", "no token")
        val flushed = t.add(120_000, "tunnel", "1.2.3.4", "no token")
        assertEquals(2, flushed.size)
        assertEquals(500, flushed.first { it.address == "1.2.3.4" }.count)
        assertEquals(1, t.all().single().count)
    }

    @Test
    fun prefsShowNoAddressWithALoginAndNoConnectionAddress() {
        val shown = OperatorPrefsView.redact(
            """{"ai":{"connections":[{"id":"c1","provider":"ollama","baseUrl":"http://me:pw@192.168.1.5:11434"}]},""" +
                """"sync":{"webdavUrl":"https://kai:hunter2@dav.example/x","webdavUser":"kai"},"note":"https://example.com/a@b"}""",
        )
        assertFalse("baseUrl" in shown || "192.168.1.5" in shown, shown)
        assertFalse("hunter2" in shown, shown)
        assertTrue(OperatorPrefsView.WITHHELD in shown && "\"kai\"" in shown && "https://example.com/a@b" in shown, shown)
    }

    @Test
    fun fiveWrongTokensInTenMinutesLockAnAddressForTen() {
        val l = TokenLockout()
        repeat(4) { l.failed("1.2.3.4", 1_000L * it) }
        assertEquals(0, l.waitMs("1.2.3.4", 5_000))
        l.failed("1.2.3.4", 5_000)
        assertEquals(10 * 60_000L, l.waitMs("1.2.3.4", 5_000))
        assertEquals(0, l.waitMs("5.6.7.8", 5_000), "per address")
        assertEquals(0, l.waitMs("1.2.3.4", 5_000 + 10 * 60_000L))
        // Spread out past the window, they never add up.
        val slow = TokenLockout()
        repeat(10) { slow.failed("9.9.9.9", it * 3 * 60_000L) }
        assertEquals(0, slow.waitMs("9.9.9.9", 30 * 60_000L))
    }

    @Test
    fun theRangeIsAWholeSlash21() {
        fun ip(s: String) = s.split('.').map { it.toInt().toByte() }.toByteArray()
        assertTrue(OperatorDoor.claude(ip("160.79.104.0")))
        assertTrue(OperatorDoor.claude(ip("160.79.111.255")))
        assertFalse(OperatorDoor.claude(ip("160.79.103.255")))
        assertFalse(OperatorDoor.claude(ip("160.79.112.0")))
        assertFalse(OperatorDoor.claude(ip("161.79.104.1")))
    }

    @Test
    fun tokensAreComparedWhole() {
        assertTrue(OperatorDoor.same("abc", "abc"))
        assertFalse(OperatorDoor.same("abc", "abd"))
        assertFalse(OperatorDoor.same("abc", "abcd"))
        assertFalse(OperatorDoor.same("", "a"))
    }

    @Test
    fun keysAndLoginsAreRefusedAndPathsStayInside() {
        listOf("../x", "a/../../b", "/etc/passwd", "C:/Windows", "C:\\x", "\\\\server\\share", "~/x", "a/./b").forEach {
            assertNull(OperatorFiles.normalise(it).path, it)
        }
        assertEquals("ai/crews", OperatorFiles.normalise("ai\\crews\\").path)
        listOf(
            "secrets", "secrets/x", "secrets/credentials.json", "browser", "browser/Default/Cookies", "cli-run/mcp.json",
            "ai/credentials.json", "ai/.credentials.tmp", "ai/remote/pins.json", "lounge/members.json", "x/desk.p12", "a/b.pem",
            "backups/before-1.3.2", "backups/before-1.3.2-2/files/ai/guides/d1.notes.json", "Backups/Before-1.making/x", "backups/replaced-2/operator/inbox.jsonl",
        ).forEach { assertNotNull(OperatorFiles.refusal(it), it) }
        listOf("", "logs/neue.log", "ai/crews/c1/log-1.jsonl", "ai/traces/2026-12-04.jsonl", "ai/swarm/x/journal.jsonl", "operator/log.jsonl", "backups", "backups/last-version.txt", "backups/Neue 2026-12-24.nmtbackup").forEach {
            assertNull(OperatorFiles.refusal(it), it)
        }
    }

    @Test
    fun aPageSaysHowToGoOn() {
        val text = "x".repeat(40_000)
        val first = OperatorPaging.page(text)
        assertTrue(first.length <= OperatorPaging.SIZE)
        assertTrue("offset=14700" in first, first.takeLast(200))
        val last = OperatorPaging.page(text, 29_400)
        assertTrue("the end" in last)
        assertEquals("short", OperatorPaging.page("short"))
    }

    @Test
    fun prefsAreSane() {
        assertEquals(OperatorPrefs.DEFAULT_PORT, OperatorPrefs(port = 80).sanitised().port)
        assertEquals("desk.labrynth.info", OperatorPrefs(hostname = "https://desk.labrynth.info/mcp").sanitised().hostname)
        assertEquals("", OperatorPrefs(hostname = "a b").sanitised().hostname)
        assertEquals(
            "claude mcp add --transport http neue-desk http://127.0.0.1:47617/mcp --header \"Authorization: Bearer t\"",
            OperatorDoor.addCommand(47617, "t"),
        )
    }

    @Test
    fun mcpListsHintsAndSendsPicturesOnlyWhenAsked() = runTest {
        val tools = listOf(
            ToolSpec("r", "reads", schema { }, ToolGroup.APP, readOnly = true),
            ToolSpec("d", "deletes", schema { }, ToolGroup.APP, destructive = true),
            ToolSpec("p", "plain", schema { }, ToolGroup.APP),
        )
        val pic = Part.Image("x.jpg", "image/jpeg", data = "AAAA")
        val call: suspend (Part.ToolUse) -> Part.ToolResult = { Part.ToolResult(it.id, it.name, "text", pictures = listOf(pic)) }
        val list = Json.parseToJsonElement(McpServerCore({ tools }, call).handle("""{"jsonrpc":"2.0","id":1,"method":"tools/list"}""").body!!)
            .jsonObject["result"]!!.jsonObject["tools"]!!.jsonArray.map { it.jsonObject }
        assertEquals("true", list[0]["annotations"]!!.jsonObject["readOnlyHint"]!!.jsonPrimitive.content)
        assertNull(list[0]["annotations"]!!.jsonObject["destructiveHint"])
        assertEquals("true", list[1]["annotations"]!!.jsonObject["destructiveHint"]!!.jsonPrimitive.content)
        assertNull(list[2]["annotations"], "a CLI's tool lists exactly as before")
        val ask = """{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"r","arguments":{}}}"""
        suspend fun content(core: McpServerCore) = Json.parseToJsonElement(core.handle(ask).body!!)
            .jsonObject["result"]!!.jsonObject["content"]!!.jsonArray.map { it.jsonObject }
        assertEquals(listOf("text"), content(McpServerCore({ tools }, call)).map { it["type"]!!.jsonPrimitive.content })
        val with = content(McpServerCore({ tools }, call, pictures = true))
        assertEquals(listOf("text", "image"), with.map { it["type"]!!.jsonPrimitive.content })
        assertEquals("AAAA", with[1]["data"]!!.jsonPrimitive.content)
        assertEquals("image/jpeg", with[1]["mimeType"]!!.jsonPrimitive.content)
    }
}
