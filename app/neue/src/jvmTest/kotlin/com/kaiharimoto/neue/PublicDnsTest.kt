package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.web.UrlGuard
import com.kaiharimoto.neue.ai.PublicDns
import com.kaiharimoto.neue.ai.PublicSockets
import io.ktor.client.request.get
import kotlinx.coroutines.runBlocking
import okhttp3.Dns
import java.io.IOException
import java.net.InetAddress
import java.net.Proxy
import java.net.ServerSocket
import java.net.SocketTimeoutException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** A page's name is connected to only where it leads to a public address ([PublicDns]). */
class PublicDnsTest {
    private fun at(vararg addresses: String) = object : Dns {
        override fun lookup(hostname: String): List<InetAddress> = addresses.map { InetAddress.getByName(it) }
    }

    private fun led(vararg addresses: String, proxies: Set<String> = emptySet()) =
        PublicDns(at(*addresses)) { proxies }.lookup("page.example").map { it.hostAddress }

    @Test
    fun onlyPublicAddressesAreHandedOn() {
        assertEquals(listOf("8.8.8.8"), led("8.8.8.8"))
        assertEquals(listOf("8.8.8.8"), led("127.0.0.1", "8.8.8.8", "192.168.0.1"))
        for (own in listOf("127.0.0.1", "10.0.0.1", "169.254.169.254", "100.64.0.1", "::1", "fd00::1", "64:ff9b:1::a00:1", "2001:0:808:808::1"))
            assertTrue("own network" in assertFailsWith<IOException>(own) { led(own) }.message!!)
    }

    @Test
    fun aProgramThatCarriesEveryNameAndAProxysOwnNameStillWork() {
        assertEquals(listOf("198.18.0.7"), led("198.18.0.7"))
        assertEquals(listOf("10.0.0.1"), led("10.0.0.1", proxies = setOf("page.example")))
    }

    @Test
    fun aNameThatLeadsHereIsNeverConnectedTo() {
        ServerSocket(0, 5, InetAddress.getByName("127.0.0.1")).use { door ->
            val url = "https://page.example:${door.localPort}/"
            fun ask(dns: Dns): Throwable? = runBlocking { runCatching { PublicDns.client(dns) { proxy(Proxy.NO_PROXY) }.use { it.get(url) } }.exceptionOrNull() }
            val failed = ask(PublicDns(at("127.0.0.1")) { emptySet() })
            assertTrue("own network" in failed?.message.orEmpty(), "$failed")
            door.soTimeout = 300
            assertFailsWith<SocketTimeoutException> { door.accept() }
        }
    }

    @Test
    fun aHostInNumbersIsNeverConnectedToHoweverItIsWritten() {
        ServerSocket(0, 5, InetAddress.getByName("127.0.0.1")).use { door ->
            val hosts = listOf(
                "127.0.0.1", "0127.0.0.1", "0127.00.00.01", "127.0.0.01", "127.0.0.1.", "127.1", "2130706433", "0x7f.0.0.1", "0177.0.0.1",
                "[::ffff:127.0.0.1]", "[::ffff:0127.0.0.1]", "[::ffff:7f00:1]", "0.0.0.0", "00.0.0.0",
            )
            PublicDns.client(proxies = { emptySet() }) { proxy(Proxy.NO_PROXY) }.use { client ->
                for (host in hosts) {
                    val url = "https://$host:${door.localPort}/"
                    // The client alone, as if the reading of the address had let it by; then the two together.
                    assertTrue(runBlocking { runCatching { client.get(url) } }.isFailure, host)
                    assertTrue(runBlocking { UrlGuard.get(client.config { followRedirects = false }, url) }.isFailure, host)
                }
            }
            door.soTimeout = 300
            assertFailsWith<SocketTimeoutException> { door.accept() }
        }
    }

    @Test
    fun aProxyOnThisNetworkIsOpened() {
        ServerSocket(0, 5, InetAddress.getByName("127.0.0.1")).use { door ->
            PublicSockets { setOf("127.0.0.1") }.createSocket().use { it.connect(door.localSocketAddress, 1_000) }
            assertFailsWith<IOException> { PublicSockets { emptySet() }.createSocket().use { it.connect(door.localSocketAddress, 1_000) } }
        }
    }

    @Test
    fun aProxyIsNeverAskedForThisComputer() {
        ServerSocket(0, 50, InetAddress.getByName("127.0.0.1")).use { door ->
            val asked = java.util.concurrent.CopyOnWriteArrayList<String>()
            val answers = kotlin.concurrent.thread(isDaemon = true) {
                while (!door.isClosed) runCatching {
                    door.accept().use { s ->
                        asked += s.getInputStream().bufferedReader().readLine().orEmpty()
                        s.getOutputStream().write("HTTP/1.1 403 No\r\nContent-Length: 0\r\n\r\n".toByteArray())
                    }
                }
            }
            PublicDns.client(proxies = { setOf("127.0.0.1") }) { proxy(Proxy(Proxy.Type.HTTP, door.localSocketAddress)) }.use { client ->
                for (host in listOf("127.0.0.xn--1-", "xn--2130706433-", "xn--localhost-", "127.0.0.1", "0127.0.0.1", "127.1", "[::1]", "localhost", "192.168.0.1", "2130706433")) {
                    assertTrue(runBlocking { runCatching { client.get("https://$host/") } }.isFailure, host)
                }
                assertEquals(emptyList(), asked.toList())
                // And it is the proxy that is asked for a public page.
                runBlocking { runCatching { client.get("https://page.example/") } }
            }
            assertEquals("CONNECT page.example:443 HTTP/1.1", asked.firstOrNull())
            door.close(); answers.join(1_000)
        }
    }
}
