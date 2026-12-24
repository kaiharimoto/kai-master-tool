package com.kaiharimoto.neue.update

import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.update.Device
import com.kaiharimoto.mastertool.core.update.GitHubReleaseApi
import com.kaiharimoto.mastertool.core.update.NeueUpdateChecker
import com.sun.net.httpserver.HttpServer
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import java.io.File
import java.net.InetSocketAddress
import java.nio.file.Files
import java.security.MessageDigest
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The way back from the new build: this version's own installer is in `updates/` before 2.0.0 is fetched, or nothing is. */
class KeepOwnInstallerTest {
    private val bytes = "a made-up installer".toByteArray()
    private var asked = 0
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
        createContext("/") { exchange ->
            asked++
            exchange.sendResponseHeaders(200, bytes.size.toLong())
            exchange.responseBody.use { it.write(bytes) }
        }
        start()
    }
    private val folder = File(Files.createTempDirectory("kept").toFile(), "updates")

    @AfterTest
    fun stop() = server.stop(0)

    private fun updates(sum: String, os: DesktopOs = DesktopOs.WINDOWS): NeueUpdates {
        val asset = """{"name":"neue-master-tool-1.3.5.msi","browser_download_url":"http://127.0.0.1:${server.address.port}/a.msi","size":${bytes.size},"digest":"sha256:$sum"}"""
        val body = """[{"tag_name":"neue-v1.3.5","prerelease":true,"html_url":"p","assets":[$asset]}]"""
        val api = GitHubReleaseApi(HttpClientFactory.create(MockEngine { respond(body, HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json")) }))
        return NeueUpdates(NeueUpdateChecker(api, "1.3.5", os, device = Device(os)), CoroutineScope(SupervisorJob() + Dispatchers.Default))
    }

    private val sum = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

    @Test
    fun itsOwnInstallerIsKeptBeforeTheStepOntoTheNewBuild() = runBlocking {
        updates(sum).keepOwn("2.0.0", "1.3.5", DesktopOs.WINDOWS, folder)
        assertContentEquals(bytes, File(folder, "neue-master-tool-1.3.5.msi").readBytes())
        assertEquals(1, asked)
        // Kept already: not fetched again.
        updates(sum).keepOwn("2.0.0", "1.3.5", DesktopOs.WINDOWS, folder)
        assertEquals(1, asked)
    }

    @Test
    fun anOrdinaryUpdateAndAPhoneKeepNothing() = runBlocking {
        updates(sum).keepOwn("1.3.6", "1.3.5", DesktopOs.WINDOWS, folder)
        updates(sum).keepOwn("2.0.0", "1.5.11", DesktopOs.ANDROID, folder)
        assertFalse(folder.exists())
        assertEquals(0, asked)
    }

    @Test
    fun whereItCannotBeKeptTheUpdateStops() = runBlocking {
        val damaged = runCatching { updates("0".repeat(64)).keepOwn("2.0.0", "1.3.5", DesktopOs.WINDOWS, folder) }.exceptionOrNull()
        assertTrue("could not be kept to go back to" in damaged?.message.orEmpty(), "$damaged")
        assertTrue(folder.listFiles().orEmpty().isEmpty())
        val none = runCatching { updates(sum).keepOwn("2.0.0", "1.3.4", DesktopOs.WINDOWS, folder) }.exceptionOrNull()
        assertTrue("GitHub has none for this computer" in none?.message.orEmpty(), "$none")
    }
}
