package com.kaiharimoto.mastertool.core.update

import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A made-up 2.0.0 offered to devices that can run it and to devices that cannot (`docs/rust/R8.md`, step 6a). */
class NewBuildTest {
    private fun release(tag: String, pre: Boolean, vararg files: String) =
        """{"tag_name":"$tag","prerelease":$pre,"html_url":"p","assets":[${files.joinToString { """{"name":"$it","browser_download_url":"https://example.test/$it","size":9}""" }}]}"""

    private fun desk(version: String) = release(
        "neue-v$version", true, "neue-master-tool-$version.msi", "neue-master-tool-$version-arm64.dmg", "neue-master-tool-$version-x64.dmg", "neue-master-tool-$version.deb",
    )

    private fun phone(version: String) = release("v$version", false, "kai-master-tool-$version.apk")

    /** What a device on [current] is told, of the releases [out]. */
    private suspend fun told(device: Device, current: String, vararg out: String): NeueUpdateStatus {
        val engine = MockEngine { request ->
            val one = request.url.encodedPath.endsWith("/latest")
            respond(if (one) out.last() else out.joinToString(",", "[", "]"), HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json"))
        }
        val arch = CpuArch.X64.takeIf { device.os == DesktopOs.MAC }
        return NeueUpdateChecker(GitHubReleaseApi(HttpClientFactory.create(engine)), current, device.os, arch, device = device).check()
    }

    private fun mac(version: String) = Device(DesktopOs.MAC, osVersion = version)

    @Test
    fun aDeviceThatRunsItIsOfferedIt() = runTest {
        val phone = assertIs<NeueUpdateStatus.Available>(told(Device(DesktopOs.ANDROID), "1.5.11", phone("2.0.0")))
        assertEquals("kai-master-tool-2.0.0.apk", phone.update.installer?.name)
        // 10.16 is macOS 11 by another name, and a Mac that does not say is offered it as ever.
        for (device in listOf(mac("11.0"), mac("10.16"), mac("15.2"), mac(""), Device(DesktopOs.WINDOWS, "10.0"), Device(DesktopOs.LINUX, "5.4.0-generic"))) {
            assertEquals("2.0.0", assertIs<NeueUpdateStatus.Available>(told(device, "1.3.5", desk("1.3.5"), desk("2.0.0")), "$device").update.versionName)
        }
    }

    @Test
    fun aPhoneWithNo64BitProcessorIsToldWhyInstead() = runTest {
        val old = Device(DesktopOs.ANDROID, has64Bit = false)
        val told = assertIs<NeueUpdateStatus.CannotRun>(told(old, "1.5.11", phone("2.0.0")))
        assertEquals("Neue 2.0.0 needs a 64-bit phone or tablet. This device stays on 1.5.11, which keeps working with your decks.", told.words)
        assertIs<NeueUpdateStatus.CannotRun>(told(old, "1.5.11", phone("2.0.1")))
        assertIs<NeueUpdateStatus.CannotRun>(told(old, "1.5.11", phone("3.1.0")))
        // The app's own patches still come.
        assertIs<NeueUpdateStatus.Available>(told(old, "1.5.11", phone("1.5.12")))
        assertEquals(NeueUpdateStatus.UpToDate, told(old, "1.5.11", phone("1.5.11")))
    }

    @Test
    fun anOldMacIsOfferedTheNewestItRunsAndThenToldWhy() = runTest {
        val old = mac("10.15.7")
        val list = arrayOf(desk("1.3.5"), desk("2.0.0"), desk("1.3.6"), desk("2.0.1"))
        assertEquals("1.3.6", assertIs<NeueUpdateStatus.Available>(told(old, "1.3.5", *list)).update.versionName)
        val told = assertIs<NeueUpdateStatus.CannotRun>(told(old, "1.3.6", *list))
        assertEquals("2.0.1", told.versionName)
        assertEquals("Neue 2.0.1 needs macOS 11. This Mac stays on 1.3.6, which keeps working with your decks.", told.words)
        assertIs<NeueUpdateStatus.CannotRun>(told(mac("10.9"), "1.3.6", *list))
    }

    @Test
    fun theStepOntoTheNewBuildIsKnown() {
        assertTrue(NewBuild.begins("1.3.5", "2.0.0"))
        assertFalse(NewBuild.begins("1.3.5", "1.3.6"))
        assertFalse(NewBuild.begins("2.0.0", "2.0.1"))
        assertFalse(NewBuild.begins("dev", "2.0.0"))
        assertNull(NewBuild.missing("1.90.0", Device(DesktopOs.ANDROID, has64Bit = false)))
    }
}
