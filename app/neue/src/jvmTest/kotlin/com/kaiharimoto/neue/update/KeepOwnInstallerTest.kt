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

    /** GitHub with thirty newer releases on its list, and 1.3.5's own there only for who asks by its tag. */
    private fun updates(sum: String, os: DesktopOs = DesktopOs.WINDOWS): NeueUpdates {
        val asset = """{"name":"neue-master-tool-1.3.5.msi","browser_download_url":"http://127.0.0.1:${server.address.port}/a.msi","size":${bytes.size},"digest":"sha256:$sum"}"""
        val engine = MockEngine { request ->
            val json = headersOf(HttpHeaders.ContentType, "application/json")
            when {
                request.url.encodedPath.endsWith("/releases") ->
                    respond((1..30).joinToString(",", "[", "]") { """{"tag_name":"neue-v2.0.$it","prerelease":true,"html_url":"p","assets":[]}""" }, HttpStatusCode.OK, json)
                request.url.encodedPath.endsWith("/releases/tags/neue-v1.3.5") ->
                    respond("""{"tag_name":"neue-v1.3.5","prerelease":true,"html_url":"p","assets":[$asset]}""", HttpStatusCode.OK, json)
                else -> respond("{}", HttpStatusCode.NotFound, json)
            }
        }
        val api = GitHubReleaseApi(HttpClientFactory.create(engine))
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
    }

    @Test
    fun whereItsReleaseIsGoneThePersonIsToldAndMayGoOn() = runBlocking {
        for (sumOf in listOf(sum, "none")) {
            // 1.3.4 has no release any more; 1.3.5's file has no sum to be checked by.
            val gone = runCatching { updates(sumOf).keepOwn("2.0.0", if (sumOf == sum) "1.3.4" else "1.3.5", DesktopOs.WINDOWS, folder) }.exceptionOrNull()
            assertTrue(gone is NeueUpdates.NoWayBack, "$gone")
            assertTrue("go on without one" in gone.message.orEmpty())
        }
    }

    /** Android ends the app from its installer's prompt and says nothing first: with Auto save off the deck's last edits were lost. */
    @Test
    fun whatIsUnsavedIsKeptBeforeTheInstallerIsAsked() {
        val order = mutableListOf<String>()
        val updates = updates(sum).apply { beforeInstaller = { order += "kept" } }
        assertEquals("said", updates.handOn(File(folder, "a.apk")) { order += it.name; "said" })
        assertEquals(listOf("kept", "a.apk"), order)
        // What cannot be kept keeps nobody from the new version.
        updates.beforeInstaller = { error("no room") }
        assertEquals("said", updates.handOn(File(folder, "b.apk")) { order += it.name; "said" })
        assertEquals("b.apk", order.last())
    }

    /** B1011: a download with no network said the host's name and the system's word for it. */
    @Test
    fun aDownloadWithNoNetworkSaysSo() {
        val url = "https://github.com/a.msi"
        assertTrue(downloadSaid(url, java.net.UnknownHostException("github.com")).startsWith("This device could not look up github.com, so"))
        assertEquals("No space left on device", downloadSaid(url, java.io.IOException("No space left on device")))
        assertEquals("GitHub returned 404", downloadSaid(url, IllegalStateException("GitHub returned 404")))
    }
}
