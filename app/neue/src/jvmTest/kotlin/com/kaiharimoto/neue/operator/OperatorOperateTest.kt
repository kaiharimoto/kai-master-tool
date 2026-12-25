package com.kaiharimoto.neue.operator

import kotlin.test.assertNotNull
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.delay
import kotlinx.coroutines.async
import kotlinx.coroutines.future.await
import java.net.http.HttpResponse
import java.net.http.HttpRequest
import java.net.http.HttpClient
import java.net.URI
import java.net.ServerSocket
import kotlin.test.BeforeTest
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.neue.platform.Platform
import java.io.File
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.operator.OperatorRun
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.duel.duelContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Operating as kai (Phase K, K.2a) on the app's real holders: settings by merge-patch, decoded whole first; a note; a key's
 * action; Ai's own tools as the person; law 5's refusals; and law 7's mark on what Claude's hand did.
 */
class OperatorOperateTest {
    /** Each test from a fresh operator folder: another test's unread hold or kept setting is not this one's (the lock reads them). */
    @BeforeTest
    fun clean() {
        File(Platform.dataDir, OperatorLog.FOLDER).listFiles().orEmpty().forEach { it.delete() }
    }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject
    private suspend fun NeueHolders.op(name: String, input: String) = OperatorOperate(this).run(name, obj(input), "here 127.0.0.1")
    private suspend fun <T> NeueHolders.main(block: NeueHolders.() -> T) = withContext(Dispatchers.Main) { block() }

    @Test
    fun settingsArePatchedWholeOrNotAtAll() = runBlocking {
        val h = TestHolders.make(scope)
        val ok = h.op(OperatorTools.SET_PREFS, """{"patch":{"theme":"INK"}}""")
        assertFalse(ok.error, ok.text)
        assertEquals(NeueTheme.INK, h.main { neue.prefs.theme })
        // A misspelt field, a value of the wrong kind: refused, and nothing changed.
        listOf("""{"patch":{"themee":"PAPER"}}""", """{"patch":{"theme":"PAPER","ai":{"factChek":false}}}""", """{"patch":{"theme":42}}""")
            .forEach { p -> val r = h.op(OperatorTools.SET_PREFS, p); assertTrue(r.error, "$p: ${r.text}") }
        assertEquals(NeueTheme.INK, h.main { neue.prefs.theme }, "a refused patch changed nothing")
        // It cannot widen itself or turn Python on.
        listOf("""{"patch":{"operator":{"door":true}}}""", """{"patch":{"world":{"python":true}}}""", """{"patch":{"mapperTrain":{"on":true}}}""",
            """{"patch":{"ai":{"connections":[]}}}""").forEach { p -> assertTrue(h.op(OperatorTools.SET_PREFS, p).error, p) }
        // Keep Neue running is its to set (kai, 2026-12-08), and nothing else comes with it.
        val before = h.main { neue.prefs.operator }
        val kept = h.op(OperatorTools.SET_PREFS, """{"patch":{"operator":{"keepRunning":true}}}""")
        assertFalse(kept.error, kept.text)
        assertEquals(before.copy(keepRunning = true), h.main { neue.prefs.operator })
        assertTrue(h.main { neue.note?.message }.orEmpty().contains("Keep Neue running is now on"))
        assertFalse(h.op(OperatorTools.SET_PREFS, """{"patch":{"operator":{"keepRunning":false}}}""").error)
        assertEquals(before.copy(keepRunning = false), h.main { neue.prefs.operator })
        // Turning itself off is the other change to its own switches it may make.
        val off = h.op(OperatorTools.SET_PREFS, """{"patch":{"operator":{"on":false}}}""")
        assertFalse(off.error, off.text)
        assertFalse(h.main { neue.prefs.operator.on })
    }

    @Test
    fun phoneTargetsShareTheDeckButNeverSilentlyNavigateTheDesktop() = runBlocking {
        val h = TestHolders.make(scope)
        suspend fun request(s: String) = h.op(OperatorTools.ACTION, s)
        val decks = """{"action":"GO_DECKS","window":"phone"}"""
        assertTrue(request(decks).error)
        assertTrue(request("""{"action":"PHONE_OPEN","width_dp":900,"height_dp":900}""").error)
        assertFalse(request("""{"action":"PHONE_OPEN","width_dp":360,"height_dp":740}""").error)
        assertFalse(request(decks).error)
        h.main {
            assertEquals(Page.BUILDER, neue.page)
            assertEquals(Page.DECKS, phoneView.neue.page)
            assertTrue(phoneView.neue.phone && phoneView.neue.touchFirst)
            assertTrue(phoneView.deps === deps && phoneView.builder === builder && phoneView.sync === sync)
            assertTrue(phoneView.ai.files === ai.files)
            assertTrue(phoneView.drag !== drag && phoneView.overlays !== overlays)
            phoneView.ai.bookVersion++
            assertEquals(phoneView.ai.bookVersion, ai.bookVersion)
            phoneView.neue.update(persist = false) { it.copy(theme = NeueTheme.INK) }
            assertEquals(NeueTheme.INK, neue.prefs.theme)
        }
        assertFalse(request("""{"action":"PHONE_ROTATE"}""").error)
        assertEquals(740, h.main { neue.preview?.width })
        assertFalse(request("""{"action":"DUEL_COMPANION","window":"phone"}""").error)
        assertTrue(h.main { phoneView.neue.companionOpen && !neue.companionOpen })
        assertFalse(request("""{"action":"DISMISS","window":"phone"}""").error)
        assertFalse(h.main { phoneView.neue.companionOpen })
        assertFalse(request("""{"action":"PHONE_CLOSE"}""").error)
        assertTrue(request(decks).error)
        assertTrue(request("""{"action":"GO_DECKS","window":"invalid"}""").error)
        assertEquals(Page.BUILDER, h.main { neue.page })
    }

    @Test
    fun aNoteAndAnActionRunAsKaisDo() = runBlocking {
        val h = TestHolders.make(scope)
        assertFalse(h.op(OperatorTools.NOTE, """{"text":"Back in five minutes"}""").error)
        assertEquals("Claude: Back in five minutes", h.main { neue.note?.message })
        val go = h.op(OperatorTools.ACTION, """{"action":"go_prep"}""")
        assertFalse(go.error, go.text)
        assertEquals(Page.PREP, h.main { neue.page })
        assertTrue(h.op(OperatorTools.ACTION, """{"action":"NO_SUCH"}""").error)
        assertFalse(OperatorActing.now, "the operator's hand is let go after the call")
    }

    @Test
    fun aisToolsRunAsThePersonAndCodexIsRefused() = runBlocking {
        val h = TestHolders.make(scope)
        val claude = AiConnection("c-1", "anthropic", model = "scripted")
        h.main { neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(claude), active = claude.id)) } }
        val calc = h.op(OperatorTools.AI_TOOL, """{"tool":"calculate","input":{"expression":"1+1"}}""")
        assertFalse(calc.error, calc.text)
        assertTrue("2" in calc.text, calc.text)
        // A World's Python and the trainer are refused whatever the connection.
        assertTrue(h.op(OperatorTools.AI_TOOL, """{"tool":"world_run","input":{"lang":"python","code":"print(1)"}}""").error)
        assertTrue(h.op(OperatorTools.AI_TOOL, """{"tool":"train_start","input":{}}""").error)
        // A connection whose app has its own shell: no run of Ai's at all.
        val codex = AiConnection("c-2", "codex", model = "x")
        h.main { neue.update { it.copy(ai = it.ai.copy(connections = listOf(claude, codex), active = codex.id)) } }
        val refused = h.op(OperatorTools.AI_TOOL, """{"tool":"calculate","input":{"expression":"1+1"}}""")
        assertTrue(refused.error && "Codex" in refused.text, refused.text)
        assertTrue(h.op(OperatorTools.CREW, """{"op":"start","brief":"look"}""").error)
    }

    @Test
    fun theOperatorsReachIsTheOneCallNeverALoopInsideIt() = runBlocking {
        val h = TestHolders.make(scope)
        val claude = AiConnection("c-1", "anthropic", model = "scripted")
        h.main {
            neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(claude), active = claude.id, tiers = TierPrefs(write = TierPrefs.OFF))) }
        }
        val input = obj("""{"key":"theme","value":"INK"}""")
        // A handler's own loop inside the operator's call: the same context, another id — Ai's ordinary path, so the tier holds.
        val nested = withContext(Dispatchers.Main + OperatorRun("here", "operator-outer")) {
            h.ai.host.run(Part.ToolUse("loop-1", "set_setting", input))
        }
        assertTrue(ToolTiers.refused(nested.content), "a nested call took the operator's reach: ${nested.content}")
        assertEquals(NeueTheme.PAPER, h.main { neue.prefs.theme })
        // The call the marker names is answered as the person.
        val mine = withContext(Dispatchers.Main + OperatorRun("here", "operator-outer")) {
            h.ai.host.run(Part.ToolUse("operator-outer", "set_setting", input))
        }
        assertFalse(ToolTiers.refused(mine.content), mine.content)
        assertEquals(NeueTheme.INK, h.main { neue.prefs.theme })
        // And through desk_ai_tool end to end: Claude's own setting, unchanged since, so the 30-day law lets it go.
        val r = h.op(OperatorTools.AI_TOOL, """{"tool":"set_setting","input":{"key":"theme","value":"PAPER"}}""")
        assertFalse(r.error, r.text)
        assertEquals(NeueTheme.PAPER, h.main { neue.prefs.theme })
        // Changed since by kai's hand: the same call is the law's to refuse (the review of G2, A3), and nothing moves.
        h.main { neue.update { it.copy(theme = NeueTheme.INK) } }
        val again = h.op(OperatorTools.AI_TOOL, """{"tool":"set_setting","input":{"key":"theme","value":"PAPER"}}""")
        assertTrue("reverse a decision of kai's" in again.text, again.text)
        assertEquals(NeueTheme.INK, h.main { neue.prefs.theme })
    }

    @Test
    fun whatClaudesHandDidIsSaidSo() = runBlocking {
        val h = TestHolders.make(scope)
        h.main {
            assertNull(duelContext(this).via, "kai's own move")
            val p = OperatorActing.asOperator { duelContext(this) }
            assertEquals(Provenance.VIA_OPERATOR, p.via)
            assertNull(duelContext(this).via)
        }
        Unit
    }

    /**
     * REDTEAM R14: turning itself off from inside a call gets that call's whole answer out — the server stops a moment later
     * (`OperatorCenter.applySoon`), never inside the request that asked, which once reset its own reply. Through the real
     * server on a free port, as Claude's client calls it.
     */
    @Test
    fun turningItselfOffFromACallGetsItsWholeAnswerOut() = runBlocking {
        val h = TestHolders.make(scope)
        val port = ServerSocket(0).use { it.localPort }
        h.main { operator.update { it.copy(on = true, port = port) } }
        withTimeout(15_000) { while (!h.operator.running) delay(20) }
        val token = assertNotNull(h.operator.token, h.operator.problem)
        val body = """{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"${OperatorTools.SET_PREFS}","arguments":{"patch":{"operator":{"on":false}}}}}"""
        val request = HttpRequest.newBuilder(URI("http://127.0.0.1:$port/mcp")).header("Content-Type", "application/json")
            .header("Authorization", "Bearer $token").POST(HttpRequest.BodyPublishers.ofString(body)).build()
        // The app's effects follow the switch as it changes (`NeueEffects`), which is before the answer is out.
        val followed = scope.async(Dispatchers.Main) {
            while (h.neue.prefs.operator.on) delay(1)
            h.operator.apply()
            h.operator.running
        }
        val r = HttpClient.newHttpClient().sendAsync(request, HttpResponse.BodyHandlers.ofString()).await()
        assertTrue(followed.await(), "it stays open until the answer is out")
        assertEquals(200, r.statusCode(), r.body())
        assertTrue("this server closes now" in r.body(), r.body())
        assertFalse(h.main { neue.prefs.operator.on })
        // And then it does close.
        withTimeout(15_000) { while (h.operator.running) delay(20) }
    }
}
