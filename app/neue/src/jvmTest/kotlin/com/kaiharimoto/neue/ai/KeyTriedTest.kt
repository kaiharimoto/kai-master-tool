package com.kaiharimoto.neue.ai

import com.anthropic.errors.AnthropicIoException
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.wire.NoList
import com.kaiharimoto.mastertool.core.ai.wire.Unreachable
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.site.SitePublish
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.lounge.LoungeCenter
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.sync.SyncCenter
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.File
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.UnknownHostException
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** What a key came to, tried and kept: only one the service refused did not work (B1013), and one that could not be kept sets nothing up (B1012). */
class KeyTriedTest {
    private val key = "sk-made-up-lantern"
    private val keys = File(Platform.dataDir, SecretFiles.FOLDER)
    private val aside = File(Platform.dataDir, "secrets-aside")

    private fun back() {
        if (keys.isFile) keys.delete()
        if (aside.exists()) aside.renameTo(keys)
    }

    @AfterTest fun away() {
        back()
        listOf(SyncCenter.WEBDAV_KEY, LoungeCenter.PASSCODE, LoungeCenter.TUNNEL, SitePublish.TOKEN, AiVideo.KEY, "connection:one", "connection:two").forEach(SecretStore::remove)
    }

    /** A file stands where the keys' folder goes: no key can be written, whoever runs this. */
    private fun unkeepable() {
        if (keys.exists()) check(keys.renameTo(aside))
        keys.writeText("in the way")
    }

    private fun answering(status: Int, body: String, does: (String) -> Unit) {
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/") { x ->
            val bytes = body.toByteArray()
            x.sendResponseHeaders(status, bytes.size.toLong())
            x.responseBody.use { it.write(bytes) }
        }
        server.start()
        try { does("http://127.0.0.1:${server.address.port}/v1") } finally { server.stop(0) }
    }

    private fun tried(base: String): String = runBlocking {
        Unreachable.keyTried(base, noList(listModels(Providers.compatible, key, base).exceptionOrNull()!!))
    }

    @Test
    fun onlyAKeyTheServiceRefusedDidNotWork() {
        answering(401, """{"error":{"message":"Incorrect key: $key"}}""") {
            val said = tried(it)
            assertTrue(said.startsWith("That key did not work: HTTP 401: Incorrect key: ") && key !in said, said)
        }
        // Google refuses with a 400, its error in a list of one.
        answering(400, """[{"error":{"code":400,"message":"API key not valid."}}]""") { assertEquals("That key did not work: HTTP 400: API key not valid.", tried(it)) }
        answering(503, """{"error":{"message":"Overloaded"}}""") { assertEquals("Could not reach 127.0.0.1: HTTP 503: Overloaded. The provider cannot answer just now: try again in a few minutes.", tried(it)) }
        val port = ServerSocket(0).use { it.localPort }
        assertTrue(tried("http://127.0.0.1:$port/v1").startsWith("Could not connect to 127.0.0.1: the network did not answer."))
        // Anthropic's library says only that the request failed, and why under it.
        val far = noList(AnthropicIoException("Request failed", UnknownHostException("api.anthropic.com")))
        assertTrue(Unreachable.keyTried(Providers.anthropic.baseUrl!!, far).startsWith("This device could not look up api.anthropic.com, so"))
        assertEquals("That key did not work: HTTP 401", Unreachable.keyTried("x", NoList(401, "HTTP 401")))
    }

    private fun connection(id: String) = AiConnection(id = id, provider = Providers.compatible.id, label = id, model = "m", baseUrl = "https://lamps.example.com/v1")

    @Test
    fun whatCannotBeKeptIsNotSetUp() = answering(207, "<d:multistatus xmlns:d=\"DAV:\"/>") { at ->
        runBlocking {
            val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            val h = TestHolders.make(scope)
            withContext(Dispatchers.Main) { assertNull(h.ai.connect(connection("one"), key)) }
            val before = h.neue.prefs
            unkeepable()
            withContext(Dispatchers.Main) {
                assertTrue(h.ai.connect(connection("two"), "another")!!.startsWith("The keys file could not be "))
                assertEquals(before.ai, h.neue.prefs.ai, "the one that works is in use still")
                // The server answers, and its password cannot be kept.
                var why: String? = null
                h.sync.connectWebDav(at, "rowan", "a made-up word") { why = it ?: "none" }
                withTimeout(20_000) { while (why == null) delay(10) }
                assertTrue(why!!.startsWith("The keys file could not be "), why)
                assertEquals(SyncPrefs.OFF, h.neue.prefs.sync.service)
                assertNull(h.lounge.setPasscode("a-quiet-night"))
                withTimeout(20_000) { while (h.lounge.problem == null) delay(10) }
                assertTrue(h.lounge.passcodeUnkept && !h.lounge.hasPasscode, h.lounge.problem)
                assertEquals(h.lounge.problem, h.neue.note?.message)
                // The videos' key, the site's token and the tunnel's.
                val unkept = "The keys file could not be "
                assertTrue(AiVideo.keep("made-up")!!.startsWith(unkept))
                h.neue.note = null
                assertFalse(h.site.setToken("made-up") || h.site.hasToken)
                assertTrue(h.neue.note!!.message.startsWith(unkept))
                assertTrue(h.lounge.setTunnelToken("eyJhIjoibWFkZS11cCJ9")!!.startsWith(unkept) && !h.lounge.hasTunnelToken)
            }
            back()
            assertEquals(key, SecretStore.get("connection:one"))
            withContext(Dispatchers.Main) {
                h.lounge.setPasscode("a-quiet-night")
                withTimeout(20_000) { while (!h.lounge.hasPasscode) delay(10) }
                assertFalse(h.lounge.passcodeUnkept)
                assertTrue(h.site.setToken("made-up") && h.site.hasToken)
                assertNull(h.lounge.setTunnelToken("eyJhIjoibWFkZS11cCJ9"))
                assertTrue(h.lounge.hasTunnelToken)
                // One kept is there still when it cannot be taken away.
                unkeepable()
                assertFalse(h.site.setToken(""))
                assertTrue(h.site.hasToken && h.lounge.setTunnelToken("eyJhIjoiYW5vdGhlciJ9") != null && h.lounge.hasTunnelToken)
                back()
                assertTrue(h.site.setToken("") && !h.site.hasToken)
            }
            scope.cancel()
        }
    }
}
