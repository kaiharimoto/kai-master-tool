package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.remote.Approval
import com.kaiharimoto.mastertool.core.ai.remote.RemoteApproval
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevices
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.remote.RemotePairing
import com.kaiharimoto.mastertool.core.sync.Sha256
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.BufferedReader
import java.io.Writer
import java.net.InetAddress
import java.net.Socket
import java.net.SocketTimeoutException
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.util.Base64
import java.util.Collections
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * O.3e: the desk's door on loopback with real phones — pairing over the session's own certificate, an unpaired phone held
 * to the pairing exchange, every yes signed over the desk's nonce, a revoked phone cut off live, and the LAN alone.
 */
class RemoteServerTest {
    private val desk = DeskCertificate.make("Kai's desk")
    private var devices = listOf<RemoteDevice>()
    private val applied = Collections.synchronizedList(mutableListOf<RemoteMessage>())
    private val logged = Collections.synchronizedList(mutableListOf<String>())
    private val server = RemoteServer(
        desk, { devices }, { devices = it }, { setOf("look-only", "study") },
        apply = { _, m -> applied += m; "done" },
        log = { logged += it },
        feed = { RemoteFeed.encode(RemoteFeed(profiles = listOf(RemoteFeed.Profile("look-only", 30), RemoteFeed.Profile("study", 45)))) },
    ).also { it.start(InetAddress.getLoopbackAddress()) }

    @AfterTest
    fun stop() = server.close()

    /** A phone: its TLS identity, its approval key, and a connection pinned to the desk. */
    private class Phone(desk: String, val tls: DeskCertificate.Made = DeskCertificate.make("Kai's phone")) {
        val approval: KeyPair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
        val ctx: SSLContext = run {
            val ks = KeyStore.getInstance("PKCS12").apply { load(null, null); setKeyEntry("me", tls.keys.private, CharArray(0), arrayOf(tls.certificate)) }
            val kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(ks, CharArray(0)) }
            SSLContext.getInstance("TLSv1.3").apply { init(kmf.keyManagers, arrayOf(Pinning({ setOf(desk) })), null) }
        }

        fun sign(kind: String, id: String, nonce: String, time: Long): Approval {
            val sig = Signature.getInstance("SHA256withECDSA").apply { initSign(approval.private); update(RemoteApproval.signed(kind, id, nonce, time)) }.sign()
            return Approval(nonce, time, Base64.getEncoder().encodeToString(sig))
        }
    }

    private class Line(val s: SSLSocket) {
        val r: BufferedReader = s.inputStream.bufferedReader()
        val w: Writer = s.outputStream.bufferedWriter()
        fun send(text: String) { w.write(text); w.write("\n"); w.flush() }
        /** The next reply or nonce; the desk's feed lines, pushed as they come, are passed over as the phone's reader does. */
        fun read(): JsonObject? {
            while (true) {
                val o = r.readLine()?.let { Json.parseToJsonElement(it) as JsonObject } ?: return null
                if (!o.containsKey("feed")) return o
            }
        }
    }

    private fun connect(p: Phone): Line = Line((p.ctx.socketFactory.createSocket(InetAddress.getLoopbackAddress(), server.port) as SSLSocket).also { it.soTimeout = 5_000; it.startHandshake() })

    private fun pair(p: Phone): RemoteDevice {
        val code = RemotePairing.read(server.openWindow(InetAddress.getLoopbackAddress()))!!
        val line = connect(p)
        line.send(RemotePairing.encode(RemotePairing.Request("Kai's phone", Base64.getEncoder().encodeToString(RemotePairing.proof(code.secret, p.tls.fingerprint)), Base64.getEncoder().encodeToString(p.approval.public.encoded))))
        assertEquals(true.toString(), line.read()!!["paired"]?.jsonPrimitive?.content)
        // Closed as the phone's own client closes it: TLS 1.3's close waits for the other side's, holding a slot till then.
        line.s.close()
        return devices.single { it.fingerprint == p.tls.fingerprint }
    }

    @Test
    fun aPhonePairsOverItsOwnCertificateAndThenTalksSigned() {
        val p = Phone(desk.fingerprint)
        val d = pair(p)
        assertEquals("Kai's phone", d.name)
        val line = connect(p)
        val nonce = line.read()!!["nonce"]!!.jsonPrimitive.content
        // Stop grants nothing: no signature.
        line.send(RemoteMessages.encode(RemoteMessage.Stop("s1")))
        assertEquals("done", line.read()!!["ok"]!!.jsonPrimitive.content)
        val n2 = line.read()!!["nonce"]!!.jsonPrimitive.content
        // A Start unsigned is refused; signed over the desk's nonce, applied; the same again, a replay, refused.
        line.send(RemoteMessages.encode(RemoteMessage.Start("study", "read the field", 30)))
        assertTrue("unlock" in line.read()!!["refused"]!!.jsonPrimitive.content)
        val n3 = line.read()!!["nonce"]!!.jsonPrimitive.content
        val signed = RemoteMessage.Start("study", "read the field", 30, p.sign("start", "study/30/" + Sha256.hex("read the field") + "/" + Sha256.hex(""), n3, System.currentTimeMillis()))
        line.send(RemoteMessages.encode(signed))
        assertEquals("done", line.read()!!["ok"]!!.jsonPrimitive.content)
        line.read()
        line.send(RemoteMessages.encode(signed))
        assertTrue(line.read()!!.containsKey("refused"), "a replay")
        assertTrue(nonce != n2 && n2 != n3)
        assertEquals(listOf("stop", "start"), applied.map { if (it is RemoteMessage.Stop) "stop" else "start" })
        assertTrue(logged.none { d.approvalKey in it || p.tls.fingerprint in it }, "never a key in the log: $logged")
    }

    /** The review: a message signed over a nonce the desk never issued is refused, never treated as nonce-less. */
    @Test
    fun aSignatureOverANonceTheDeskNeverIssuedIsRefused() {
        val p = Phone(desk.fingerprint)
        pair(p)
        val line = connect(p)
        line.read()
        line.send(RemoteMessages.encode(RemoteMessage.Start("study", "x", 30, p.sign("start", "study/30/" + Sha256.hex("x") + "/" + Sha256.hex(""), "made-up", System.currentTimeMillis()))))
        assertTrue("nonce" in line.read()!!["refused"]!!.jsonPrimitive.content)
        assertTrue(applied.isEmpty())
    }

    /** Rule 2: an unpaired phone in the window may only pair; anything else is a failure, and five close the window. */
    @Test
    fun anUnpairedPhoneInTheWindowMayOnlyPair() {
        val code = RemotePairing.read(server.openWindow(InetAddress.getLoopbackAddress()))!!
        val p = Phone(desk.fingerprint)
        repeat(RemotePairing.MOST_FAILURES) {
            val line = connect(p)
            line.send(RemoteMessages.encode(RemoteMessage.Stop("s1")))
            assertTrue(line.read()!!.containsKey("refused"))
        }
        assertTrue(applied.isEmpty(), "nothing an unpaired phone sends is applied")
        assertEquals(0, server.windowLeft(), "five failures closed the window")
        // Closed: even the right proof is refused now, and so is the handshake.
        assertTrue(runCatching {
            val line = connect(p)
            line.send(RemotePairing.encode(RemotePairing.Request("x", Base64.getEncoder().encodeToString(RemotePairing.proof(code.secret, p.tls.fingerprint)), "a")))
            line.read()!!.containsKey("paired")
        }.getOrDefault(false).not())
        assertTrue(devices.isEmpty())
    }

    @Test
    fun aRevokedPhoneIsCutOffLive() {
        val p = Phone(desk.fingerprint)
        val d = pair(p)
        val line = connect(p)
        line.read()
        server.revoke(d.fingerprint)
        assertTrue(runCatching { line.read() }.getOrNull() == null, "its socket closed")
        assertTrue(runCatching { connect(p).read() }.isFailure || runCatching { connect(p).read() }.getOrNull() == null, "and it cannot come back")
        assertTrue(devices.isEmpty())
    }

    @Test
    fun theDoorIsOnTheLanAlone() {
        assertTrue(RemoteServer.lan(InetAddress.getByName("192.168.1.20")))
        assertTrue(RemoteServer.lan(InetAddress.getByName("10.0.0.5")))
        assertTrue(RemoteServer.lan(InetAddress.getByName("172.16.0.9")) && RemoteServer.lan(InetAddress.getByName("172.31.255.1")))
        assertTrue(!RemoteServer.lan(InetAddress.getByName("172.32.0.1")), "outside 172.16/12")
        assertTrue(!RemoteServer.lan(InetAddress.getByName("169.254.10.1")), "link-local refused on purpose: no LAN the person chose")
        assertTrue(RemoteServer.lan(InetAddress.getLoopbackAddress()))
        assertTrue(!RemoteServer.lan(InetAddress.getByName("0.0.0.0")))
        assertTrue(!RemoteServer.lan(InetAddress.getByName("8.8.8.8")))
        val other = RemoteServer(desk, { emptyList() }, {}, { emptySet() }, { _, _ -> "" }, {})
        assertTrue(runCatching { other.start(InetAddress.getByName("0.0.0.0")) }.isFailure)
    }

    @Test
    fun theDesksIdentityIsMadeOnceAndKept() {
        val store = HashMap<String, String>()
        val a = RemoteServer.identity({ store[it] }, { k, v -> store[k] = v }, "Kai's desk")
        val b = RemoteServer.identity({ store[it] }, { k, v -> store[k] = v }, "Kai's desk")
        assertEquals(a.fingerprint, b.fingerprint)
        assertEquals(setOf(RemoteServer.KEY, RemoteServer.CERT), store.keys)
    }

    /** A phone before Android 10 speaks TLS 1.2: accepted with ECDHE-ECDSA and AES-GCM, and nothing weaker. */
    @Test
    fun aTls12PhoneIsHeardWithForwardSecrecyOnly() {
        val p = Phone(desk.fingerprint)
        pair(p)
        val s = p.ctx.socketFactory.createSocket(InetAddress.getLoopbackAddress(), server.port) as SSLSocket
        s.enabledProtocols = arrayOf("TLSv1.2")
        s.soTimeout = 5_000
        s.startHandshake()
        assertEquals("TLSv1.2", s.session.protocol)
        val suite = s.session.cipherSuite
        assertTrue(suite.startsWith("TLS_ECDHE_ECDSA_WITH_AES_") && (suite.endsWith("_GCM_SHA256") || suite.endsWith("_GCM_SHA384")), suite)
        s.close()
        val weak = p.ctx.socketFactory.createSocket(InetAddress.getLoopbackAddress(), server.port) as SSLSocket
        weak.enabledProtocols = arrayOf("TLSv1.2")
        weak.enabledCipherSuites = weak.supportedCipherSuites.filter { "CBC" in it }.toTypedArray()
        weak.soTimeout = 5_000
        assertTrue(runCatching { weak.startHandshake() }.isFailure, "a CBC suite is refused")
    }

    /** The phone's own client (`PhoneLink`, what the APK runs) against the real door: pair, stop, a signed start. */
    @Test
    fun thePhonesOwnLinkPairsAndTalks() {
        val p = Phone(desk.fingerprint)
        val code = RemotePairing.read(server.openWindow(InetAddress.getLoopbackAddress()))!!
        val said = PhoneLink.pair(code, p.ctx, "Kai's phone", p.tls.fingerprint, Base64.getEncoder().encodeToString(p.approval.public.encoded))
        assertEquals(null, said)
        val sign: suspend (ByteArray) -> ByteArray = { data -> Signature.getInstance("SHA256withECDSA").apply { initSign(p.approval.private); update(data) }.sign() }
        val feeds = Collections.synchronizedList(mutableListOf<RemoteFeed>())
        PhoneLink.open(code, p.ctx) { feeds += it }.use { link -> runBlocking {
            assertEquals("done", link.send(RemoteMessage.Stop("s1"), System.currentTimeMillis(), sign).ok)
            assertEquals("done", link.send(RemoteMessage.Start("study", "read the field", 45), System.currentTimeMillis(), sign).ok)
            val forged = link.send(RemoteMessage.Start("study", "again", 45), System.currentTimeMillis()) { ByteArray(70) }
            assertTrue(forged.refused != null, "a signature not of the approval key")
            assertEquals("done", link.send(RemoteMessage.Answer("s1", "q1", RemoteMessages.YES, print = "pq1"), System.currentTimeMillis(), sign).ok)
        } }
        assertEquals(3, applied.size)
        // The desk's feed reached the phone as it came, between the replies.
        assertTrue(feeds.isNotEmpty() && feeds.last().profiles.map { it.name to it.minutes } == listOf("look-only" to 30, "study" to 45), "$feeds")
    }

    /** The emulator walk's find (4ed0f577): a second connection of the same phone closing never spends the live line's nonce. */
    @Test
    fun anotherSocketClosingLeavesTheLiveLinesYesGood() {
        val p = Phone(desk.fingerprint)
        pair(p)
        val sign: suspend (ByteArray) -> ByteArray = { data -> Signature.getInstance("SHA256withECDSA").apply { initSign(p.approval.private); update(data) }.sign() }
        val code = RemotePairing.Code("127.0.0.1", server.port, ByteArray(16), desk.fingerprint)
        PhoneLink.open(code, p.ctx).use { link -> runBlocking {
            assertEquals("done", link.send(RemoteMessage.Stop("s1"), System.currentTimeMillis(), sign).ok)
            // Another socket of the same phone, opened and closed.
            connect(p).also { assertTrue(it.read()!!.containsKey("nonce")) }.s.close()
            Thread.sleep(300)
            val r = link.send(RemoteMessage.Start("study", "read the field", 45), System.currentTimeMillis(), sign)
            assertEquals("done", r.ok, r.refused)
        } }
    }

    /** The review of 7e31419e: a line with no end closes the connection at the limit, and the desk keeps nothing of it. */
    @Test
    fun aLineWithNoEndClosesTheConnection() {
        val p = Phone(desk.fingerprint)
        pair(p)
        val line = connect(p)
        line.read()
        val before = Runtime.getRuntime().let { System.gc(); it.totalMemory() - it.freeMemory() }
        val chunk = "x".repeat(64 * 1024)
        val wrote = runCatching { repeat(16) { line.w.write(chunk); line.w.flush() } }
        val closed = runCatching { line.read() }.getOrNull() == null
        assertTrue(closed, "the desk closed the line (wrote all: ${wrote.isSuccess})")
        val after = Runtime.getRuntime().let { System.gc(); it.totalMemory() - it.freeMemory() }
        assertTrue(after - before < 8L * 1024 * 1024, "memory stayed flat: ${(after - before) / 1024} KB")
        assertTrue(applied.isEmpty())
        // And the reader itself: past its limit it throws, never grows.
        assertTrue(runCatching { RemoteServer.lineOf("y".repeat(RemoteMessages.MOST + 1).reader(), RemoteMessages.MOST) }.isFailure)
        assertEquals("ok", RemoteServer.lineOf("ok\nmore".reader(), RemoteMessages.MOST))
    }

    /** The review of 7e31419e: a full list refuses pairing in words, never "paired" with nothing pinned. */
    @Test
    fun aFullListRefusesPairing() {
        devices = (0 until RemoteDevices.MOST).map { RemoteDevice("phone $it", "fp$it", "k", 0) }
        val p = Phone(desk.fingerprint)
        val code = RemotePairing.read(server.openWindow(InetAddress.getLoopbackAddress()))!!
        val line = connect(p)
        line.send(RemotePairing.encode(RemotePairing.Request("Kai's phone", Base64.getEncoder().encodeToString(RemotePairing.proof(code.secret, p.tls.fingerprint)), Base64.getEncoder().encodeToString(p.approval.public.encoded))))
        val o = line.read()!!
        assertTrue("unpair one" in (o["refused"]?.jsonPrimitive?.content ?: ""), "$o")
        assertEquals(RemoteDevices.MOST, devices.size)
    }

    /** The review of 7e31419e: past a few connections at once the door closes the next. */
    @Test
    fun theDoorServesAFewConnectionsAtOnce() {
        val p = Phone(desk.fingerprint)
        pair(p)
        Thread.sleep(300)
        val held = (0 until RemoteServer.MOST_OPEN).map { connect(p).also { it.read() } }
        val extra = runCatching { connect(p).read() }.getOrNull()
        assertEquals(null, extra, "the next connection is closed")
        held.first().s.close()
        Thread.sleep(300)
        assertTrue(connect(p).read()!!.containsKey("nonce"), "one closed makes room")
        held.forEach { runCatching { it.s.close() } }
    }

    /**
     * The red team on 680dbe9c: connections that open and never finish a handshake cannot hold the door shut. A pinned phone
     * takes the place of the oldest, and an unfinished one is closed at its deadline, never kept a read at a time.
     */
    @Test
    fun stalledHandshakesCannotShutOutAPinnedPhone() {
        val p = Phone(desk.fingerprint)
        pair(p)
        Thread.sleep(300)
        // Stalled connections from other addresses (any 127.x is this computer on Linux), each address within its own cap.
        fun from(n: Int) = Socket(InetAddress.getLoopbackAddress(), server.port, InetAddress.getByName("127.0.0.${n + 2}"), 0).also { it.soTimeout = 15_000 }
        val stalled = (0 until RemoteServer.MOST_OPEN).map { from(it / RemoteServer.UNPROVED_PER_ADDRESS) }
        Thread.sleep(300)
        assertTrue(connect(p).read()!!.containsKey("nonce"), "the pinned phone got in past them")
        // The rest are closed by their deadline, the whole handshake's, without a word.
        val closedBy = System.currentTimeMillis() + RemoteServer.HANDSHAKE_MS + 3_000
        // The desk may say a TLS alert as it closes one (a few bytes), then the stream ends.
        stalled.drop(1).forEach { s ->
            val ended = runCatching { val input = s.getInputStream(); var n = 0; while (input.read() >= 0) { n++; check(n < 64) }; true }.getOrDefault(true)
            assertTrue(ended)
        }
        assertTrue(System.currentTimeMillis() < closedBy, "closed within the handshake's deadline")
        stalled.forEach { runCatching { it.close() } }
    }

    /**
     * The re-check of f3caf14a: one address holds at most [RemoteServer.UNPROVED_PER_ADDRESS] unproved places, so a flood
     * from it is refused at once and never pushes out another address's handshake; and a flood leaves the door listening.
     */
    @Test
    fun oneAddressCannotFloodTheDoor() {
        val flood = (0 until 40).map { runCatching { Socket(InetAddress.getLoopbackAddress(), server.port, InetAddress.getByName("127.0.0.9"), 0).also { it.soTimeout = 3_000 } }.getOrNull() }
        Thread.sleep(300)
        val open = flood.filterNotNull().count { s -> runCatching { s.getInputStream().read() }.fold({ it >= 0 }, { it is SocketTimeoutException }) }
        assertTrue(open <= RemoteServer.UNPROVED_PER_ADDRESS, "at most a few held from one address: $open")
        // The door still answers a paired phone afterwards.
        val p = Phone(desk.fingerprint)
        pair(p)
        assertTrue(connect(p).read()!!.containsKey("nonce"))
        flood.forEach { runCatching { it?.close() } }
    }

    /**
     * The reviewer's note on 3c45f2e0: in the pairing window a stranger's handshake completes, yet it stays unproved: it counts
     * against its address and may be pushed out, so a neighbour cannot crowd the LAN while the window is open.
     */
    @Test
    fun aStrangerInThePairingWindowStaysUnproved() {
        server.openWindow(InetAddress.getLoopbackAddress())
        val strangers = (0 until 4).map {
            runCatching {
                val p = Phone(desk.fingerprint)
                (p.ctx.socketFactory.createSocket(InetAddress.getLoopbackAddress(), server.port, InetAddress.getByName("127.0.0.7"), 0) as SSLSocket)
                    .also { it.soTimeout = 3_000; it.startHandshake() }
            }.getOrNull()
        }
        Thread.sleep(300)
        val held = strangers.filterNotNull().count { s -> runCatching { s.inputStream.read() }.fold({ it >= 0 }, { it is SocketTimeoutException }) }
        assertTrue(held <= RemoteServer.UNPROVED_PER_ADDRESS, "at most a few from one address, window or not: $held")
        strangers.forEach { runCatching { it?.close() } }
    }

    /** B540: a phone that follows a run says nothing, and is not taken for one that is gone; with nothing going, a silent line closes. */
    @Test
    fun aPhoneThatOnlyFollowsKeepsItsLineWhileARunGoes() {
        fun crew(over: Boolean) = RemoteFeed.encode(RemoteFeed(crews = listOf(RemoteFeed.Crew("c1", "A made-up run", emptyList(), over = over))))
        var now = crew(over = false)
        val quick = RemoteServer(
            desk, { devices }, { devices = it }, { emptySet() }, apply = { _, _ -> "done" }, log = {}, feed = { now }, idleMs = 3_000, againMs = 500,
        ).also { it.start(InetAddress.getLoopbackAddress()) }
        try {
            val p = Phone(desk.fingerprint)
            pair(p)
            val s = p.ctx.socketFactory.createSocket(InetAddress.getLoopbackAddress(), quick.port) as SSLSocket
            s.soTimeout = 20_000
            val r = s.inputStream.bufferedReader()
            val began = System.nanoTime()
            fun seconds() = (System.nanoTime() - began) / 1e9
            // Nothing is said by the phone and nothing changes at the desk for more than twice the silence allowed.
            while (seconds() < 8) assertTrue(r.readLine() != null, "closed after ${seconds()} s with a run going")
            // Words cut off half way are no silence: that line ends, though the run goes on.
            val cut = p.ctx.socketFactory.createSocket(InetAddress.getLoopbackAddress(), quick.port) as SSLSocket
            cut.soTimeout = 20_000
            cut.outputStream.apply { write("{\"type\":".toByteArray()); flush() }
            val words = cut.inputStream.bufferedReader()
            while (words.readLine() != null) assertTrue(seconds() < 20, "a line cut off half way stays")
            now = crew(over = true)
            while (r.readLine() != null) assertTrue(seconds() < 40, "a silent line with nothing going stays")
        } finally {
            quick.close()
        }
    }

    /** Whoever knocks and says no handshake is said once a minute, however often it knocks. */
    @Test
    fun strangersCannotFillTheLog() {
        repeat(12) {
            Socket(InetAddress.getLoopbackAddress(), server.port).use { s ->
                s.soTimeout = 5_000
                runCatching {
                    s.getOutputStream().apply { write("no handshake at all\n".toByteArray()); flush() }
                    while (s.getInputStream().read() >= 0) Unit
                }
            }
        }
        val until = System.currentTimeMillis() + 5_000
        while (logged.isEmpty() && System.currentTimeMillis() < until) Thread.sleep(20)
        Thread.sleep(300)
        assertEquals(1, logged.size, logged.toString())
    }
}
