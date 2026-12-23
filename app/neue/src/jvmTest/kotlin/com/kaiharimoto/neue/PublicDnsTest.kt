package com.kaiharimoto.neue

import com.kaiharimoto.neue.ai.PublicDns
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
}
