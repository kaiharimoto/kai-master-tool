package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevices
import java.net.InetAddress
import java.net.Socket
import java.security.KeyStore
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLServerSocket
import javax.net.ssl.SSLSocket
import kotlin.concurrent.thread
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.fail

/**
 * B621: an end that goes quiet — it finishes the handshake, then reads nothing and says nothing — holds up nothing that closes
 * it: not the door, not an unpairing, not the loop that listens, not the phone's own line. Java's TLS socket says goodbye as it
 * closes and waits to be heard, and where a write is already waiting it waits behind that.
 */
class QuietPeerTest {
    private val loopback = InetAddress.getLoopbackAddress()
    private val desk = DeskCertificate.make("A desk")
    private val phone = DeskCertificate.make("A phone")
    private val other = DeskCertificate.make("Another phone")

    @Volatile private var devices = listOf(paired("First", phone), paired("Second", other))

    @Volatile private var feed = MUCH
    private val held = mutableListOf<AutoCloseable>()
    private val server = RemoteServer(
        desk, { devices }, { devices = it }, { emptySet() }, apply = { _, _ -> "done" }, log = {}, feed = { feed },
    ).also { it.start(loopback) }

    @AfterTest
    fun letGo() {
        // The quiet ends first and roughly, so a door that still waits is let go and the next test has its own.
        held.forEach { runCatching { it.close() } }
        thread(isDaemon = true) { server.close() }
    }

    private fun paired(name: String, made: DeskCertificate.Made) = RemoteDevice(name, made.fingerprint, "", 1L)

    private fun context(me: DeskCertificate.Made, trusts: String): SSLContext {
        val ks = KeyStore.getInstance("PKCS12").apply { load(null, null); setKeyEntry("me", me.keys.private, CharArray(0), arrayOf(me.certificate)) }
        val kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(ks, CharArray(0)) }
        return SSLContext.getInstance("TLS").apply { init(kmf.keyManagers, arrayOf(Pinning({ setOf(trusts) })), null) }
    }

    /** A phone that finishes the handshake, then reads nothing; [version] of TLS alone. */
    private fun quiet(made: DeskCertificate.Made, version: String): SSLSocket {
        val plain = Socket(loopback, server.port).also { held += it }
        val s = context(made, desk.fingerprint).socketFactory.createSocket(plain, loopback.hostAddress, server.port, true) as SSLSocket
        s.enabledProtocols = arrayOf(version)
        s.startHandshake()
        return s
    }

    /** Until the desk's write to a phone that will not read it has stood still for half a second, waiting for room. */
    private fun untilItWaits() {
        var still = 0
        until("the desk waits in a write") {
            val waits = Thread.getAllStackTraces().any { (t, at) -> "a remote phone" in t.name && at.any { it.methodName == "implWrite" } && at.any { it.methodName == "park" } }
            still = if (waits) still + 1 else 0
            still >= 25
        }
    }

    private fun until(what: String, ms: Long = 10_000, so: () -> Boolean) {
        val end = System.nanoTime() + ms * 1_000_000
        while (!so()) { if (System.nanoTime() > end) fail("never: $what"); Thread.sleep(20) }
    }

    private fun quickly(what: String, does: () -> Unit) {
        val threw = AtomicReference<Throwable?>()
        val t = thread(isDaemon = true, name = "quickly") { try { does() } catch (e: Throwable) { threw.set(e) } }
        t.join(TimeUnit.SECONDS.toMillis(LIMIT))
        if (t.isAlive) fail("$what still waits after $LIMIT s:\n" + t.stackTrace.take(30).joinToString("\n") { "  at $it" })
        threw.get()?.let { throw it }
    }

    private fun gone() = until("the threads that served the phone end") { Thread.getAllStackTraces().keys.none { "a remote phone" in it.name } }

    @Test
    fun theDoorClosesOnAPhoneThatReadsNothing() {
        quiet(phone, "TLSv1.3")
        untilItWaits()
        quickly("closing the door") { server.close() }
        gone()
    }

    @Test
    fun theDoorClosesOnAnOlderPhoneThatReadsNothing() {
        quiet(phone, "TLSv1.2")
        untilItWaits()
        quickly("closing the door") { server.close() }
        gone()
    }

    @Test
    fun aPhoneThatReadsNothingIsUnpaired() {
        quiet(phone, "TLSv1.3")
        untilItWaits()
        quickly("unpairing") { server.revoke(phone.fingerprint) }
        assertEquals(null, RemoteDevices.of(devices, phone.fingerprint))
        gone()
    }

    @Test
    fun theDoorClosesOnAPhoneThatOnlySaysNothing() {
        feed = ""
        for (version in listOf("TLSv1.3", "TLSv1.2")) quiet(if (version == "TLSv1.3") phone else other, version)
        until("both are served") { Thread.getAllStackTraces().keys.count { "a remote phone's feed" in it.name } == 2 }
        quickly("closing the door") { server.close() }
        gone()
    }

    @Test
    fun theDoorClosesOnAConnectionThatNeverShakesHands() {
        held += Socket(loopback, server.port)
        until("it is served") { Thread.getAllStackTraces().keys.any { "a remote phone" in it.name } }
        quickly("closing the door") { server.close() }
        gone()
    }

    /** The phone's own line: the desk shakes hands and goes quiet, with the phone's last message unread. */
    @Test
    fun thePhonesLineClosesOnADeskThatSaysNothing() {
        val ss = context(desk, phone.fingerprint).serverSocketFactory.createServerSocket(0, 1, loopback) as SSLServerSocket
        held += ss
        thread(isDaemon = true) { runCatching { val s = ss.accept() as SSLSocket; held += s; s.startHandshake() } }
        val link = PhoneLink.open(loopback.hostAddress, ss.localPort, context(phone, desk.fingerprint))
        Thread.sleep(200)
        quickly("closing the phone's line") { link.close() }
        until("its reader ends") { Thread.getAllStackTraces().values.none { at -> at.any { "PhoneLink" in it.className } } }
    }

    @Test
    fun theDoorGoesOnListeningWhileAPhoneReadsNothing() {
        quiet(phone, "TLSv1.3")
        untilItWaits()
        feed = ""
        quickly("another phone's handshake") { quiet(other, "TLSv1.3") }
        quickly("closing the door") { server.close() }
        gone()
    }

    private companion object {
        /** In seconds. A close that waits waits for minutes, or for ever. */
        const val LIMIT = 5L

        /** Far more than a loopback connection holds unread, so the desk's write waits. Once for every test: it is 48 MB. */
        val MUCH = ByteArray((48 shl 20) + 2) { i -> (if (i == 0 || i == (48 shl 20) + 1) '"' else 'x').code.toByte() }.toString(Charsets.ISO_8859_1)
    }
}
